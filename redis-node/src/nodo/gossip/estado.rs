use rand::random;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use super::mensaje::{EstadoNodo, GossipMessage, NodoInfo, RolNodo, TipoMensaje};
use super::network::enviar_fail_a_todos;
use super::utils::timestamp_actual;
use crate::Logger;
use crate::nodo::gossip::common::registrar_sospecha;

#[derive(Default)]
pub struct TablaDeEstado {
    pub nodos: HashMap<String, NodoInfo>,
    pub sospechas: HashMap<String, HashSet<String>>,
}

impl TablaDeEstado {
    pub fn obtener_info_de_hermanos(&self, slots: &Vec<(u16, u16)>) -> Vec<String> {
        self.nodos
            .values()
            .filter(|nodo| nodo.slots == *slots && nodo.estado != EstadoNodo::Fail)
            .map(|nodo| nodo.id.clone())
            .collect()
    }
}

pub fn elegir_nodo_aleatorio_disponible(
    tabla_arc: &Arc<Mutex<TablaDeEstado>>,
    self_id: &str,
) -> Option<NodoInfo> {
    let tabla = tabla_arc.lock().ok()?;
    let mut indice_a_nodo: HashMap<usize, &NodoInfo> = HashMap::new();

    let mut idx = 0;
    for (id, nodo) in tabla.nodos.iter() {
        if id != self_id && nodo.estado != EstadoNodo::Fail {
            indice_a_nodo.insert(idx, nodo);
            idx += 1;
        }
    }

    if idx == 0 {
        return None;
    }

    let elegido = random::<usize>() % idx;
    indice_a_nodo.get(&elegido).cloned().cloned()
}

/// Verifica si el nodo sospechado debe ser marcado como FAIL según distintos mecanismos de quorum.
/// Devuelve un `GossipMessage` tipo FAIL si se alcanza quorum.
pub fn verificar_quorum_y_marcar_fail(
    self_info: &NodoInfo,
    sospechado: &str,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) -> Option<GossipMessage> {
    let hay_master_distinto_vivo = tabla.nodos.values().any(|n| {
        matches!(n.rol, RolNodo::Master) && n.estado != EstadoNodo::Fail && n.id != sospechado
    });

    if hay_master_distinto_vivo {
        if self_info.rol != RolNodo::Master {
            return None;
        }
        verificar_quorum_entre_masters(self_info, sospechado, tabla, logger)
    } else {
        logger.log_event(
            "[GOSSIP][WARN] No hay mas masters distintos del sospechado en el cluster, las replicas evaluaran si el master sigue vivo".to_string()
        );
        verificar_quorum_entre_replicas(self_info, sospechado, tabla, logger)
    }
}

/// Verifica si hay quorum de masters para marcar al nodo como FAIL.
fn verificar_quorum_entre_masters(
    self_info: &NodoInfo,
    sospechado: &str,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) -> Option<GossipMessage> {
    let sospechosos = obtener_sospechosos(sospechado, tabla, self_info, |n| {
        n.rol == RolNodo::Master && n.estado != EstadoNodo::Fail
    });

    let quorum = tabla
        .nodos
        .values()
        .filter(|n| n.rol == RolNodo::Master && n.estado != EstadoNodo::Fail)
        .count()
        / 2
        + 1;

    let sospechas_de_masters = sospechosos.len();

    if sospechas_de_masters > 0 {
        logger.log_event(format!(
            "[GOSSIP] QUORUM_MASTERS: sospechas de masters sobre {} → {}/{}",
            sospechado, sospechas_de_masters, quorum
        ));
        logger.log_event(format!(
            "[GOSSIP] QUORUM_MASTERS: los nodos {:?} sospechan que {} está fallando",
            sospechosos, sospechado
        ));
    } else {
        println!("0 sospechas");
    }

    if sospechas_de_masters >= quorum {
        marcar_fail_y_emitir_mensaje(sospechado, self_info, tabla, logger, "masters")
    } else {
        None
    }
}

/// Devuelve una lista de nodos que sospechan que `sospechado` está fallando y cumplen un filtro dado.
/// El nodo que ejecuta la verificación también se agrega si cumple el filtro y es réplica del sospechado.
fn obtener_sospechosos<F>(
    sospechado: &str,
    tabla: &TablaDeEstado,
    self_info: &NodoInfo,
    filtro: F,
) -> Vec<String>
where
    F: Fn(&NodoInfo) -> bool,
{
    let mut sospechosos: Vec<String> = tabla
        .nodos
        .values()
        .filter(|n| filtro(n))
        .filter(|n| {
            tabla
                .sospechas
                .get(sospechado)
                .is_some_and(|s| s.contains(&n.id))
        })
        .map(|n| n.id.clone())
        .collect();

    // Agregar el self-vote solo si no estaba ya en sospechas
    let ya_sospecha = tabla
        .sospechas
        .get(sospechado)
        .is_some_and(|s| s.contains(&self_info.id));

    if filtro(self_info) && !ya_sospecha {
        sospechosos.push(self_info.id.clone());
    }

    println!(
        "[DEBUG] Sospechosos del nodo '{}': {:?}. Total = {}",
        sospechado,
        sospechosos,
        sospechosos.len()
    );

    sospechosos
}

/// Verifica si hay quorum de réplicas del master sospechado para marcarlo como FAIL.
fn verificar_quorum_entre_replicas(
    self_info: &NodoInfo,
    sospechado: &str,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) -> Option<GossipMessage> {
    let sospechosos = obtener_sospechosos(
        sospechado,
        tabla,
        self_info,
        |n| matches!(n.rol, RolNodo::Replica(ref m_id) if m_id == sospechado),
    );

    let total_replicas = tabla
        .nodos
        .values()
        .filter(|n| {
            matches!(n.rol, RolNodo::Replica(ref m_id) if m_id == sospechado)
                && n.estado != EstadoNodo::Fail
        })
        .count();

    let sospechas_de_replicas = sospechosos.len();
    let quorum = if total_replicas <= 1 {
        1
    } else {
        total_replicas / 2 + 1
    };

    if sospechas_de_replicas > 0 {
        logger.log_event(format!(
            "[GOSSIP] QUORUM_REPLICAS: sospechas de réplicas sobre {} → {}/{}",
            sospechado, sospechas_de_replicas, quorum
        ));

        logger.log_event(format!(
            "[GOSSIP] QUORUM_REPLICAS: los nodos {:?} sospechan que {} está fallando",
            sospechosos, sospechado
        ));
    } else {
        println!("0 sospechas");
    }

    if sospechas_de_replicas >= quorum {
        marcar_fail_y_emitir_mensaje(sospechado, self_info, tabla, logger, "replicas")
    } else {
        None
    }
}

/// Marca al nodo como FAIL y devuelve el mensaje de gossip correspondiente.
fn marcar_fail_y_emitir_mensaje(
    sospechado: &str,
    self_info: &NodoInfo,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
    motivo: &str,
) -> Option<GossipMessage> {
    if let Some(nodo) = tabla.nodos.get_mut(sospechado) {
        if nodo.estado != EstadoNodo::Fail {
            nodo.estado = EstadoNodo::Fail;
            logger.log_event(format!(
                "[GOSSIP] FAIL DETECTADO ({}): nodo {} marcado como FAIL",
                motivo, sospechado
            ));

            let mut flags_emisor = self_info.flags.clone();
            if let RolNodo::Replica(_master_id) = &self_info.rol {
                flags_emisor.push("replica".to_string());
            }

            return Some(GossipMessage {
                tipo: TipoMensaje::Fail,
                id_emisor: self_info.id.clone(),
                ip: self_info.ip.clone(),
                puerto: self_info.puerto,
                puerto_gossip: self_info.puerto_gossip,
                flags: flags_emisor,
                timestamp_ping: nodo.ultimo_ping,
                timestamp_pong: nodo.ultimo_pong,
                gossip_section: vec![nodo.clone()],
                failover_auth_request: None,
                failover_auth_ack: None,
            });
        }
    }
    None
}

pub fn verificar_timeouts(self_info: &NodoInfo, tabla: &mut TablaDeEstado, logger: &Arc<Logger>) {
    const TIEMPO_PONG_MAX: u64 = 10;
    let ahora = timestamp_actual();

    let mut nodos_a_marcar: Vec<String> = vec![];

    for (id, nodo) in tabla.nodos.iter_mut() {
        if id == &self_info.id || nodo.estado == EstadoNodo::Fail {
            continue;
        }

        if nodo.ultimo_ping == 0 {
            continue;
        }

        let pong_es_viejo = nodo.ultimo_pong < nodo.ultimo_ping;
        let timeout_superado = ahora.saturating_sub(nodo.ultimo_ping) > TIEMPO_PONG_MAX;

        if pong_es_viejo && timeout_superado {
            logger.log_event(format!(
                "[GOSSIP] Timeout detectado para nodo {} ({}s sin PONG) → marcado como PFAIL",
                nodo.id,
                ahora.saturating_sub(nodo.ultimo_ping)
            ));
            nodo.estado = EstadoNodo::PFail;
            nodos_a_marcar.push(id.clone());
        }
    }

    for id in nodos_a_marcar {
        registrar_sospecha(&self_info.id, &id, tabla, logger);
    }
}

pub fn marcar_como_pfail(nodo: &mut NodoInfo) {
    if nodo.estado != EstadoNodo::PFail {
        nodo.estado = EstadoNodo::PFail;
    }
}

pub fn verificar_failovers(self_info: &NodoInfo, tabla: &mut TablaDeEstado, logger: &Arc<Logger>) {
    let nodos_pfail: Vec<String> = tabla
        .nodos
        .values()
        .filter(|n| n.estado == EstadoNodo::PFail)
        .map(|n| n.id.clone())
        .collect();

    for id in nodos_pfail {
        if let Some(fail_msg) = verificar_quorum_y_marcar_fail(self_info, &id, tabla, logger) {
            enviar_fail_a_todos(self_info, tabla, &fail_msg);
        }
    }
}
