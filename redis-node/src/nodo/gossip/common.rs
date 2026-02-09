use std::{collections::HashSet, sync::Arc};

use logger::Logger;

use crate::nodo::gossip::{
    EstadoNodo, GossipMessage, NodoInfo, RolNodo, TablaDeEstado, timestamp_actual,
};

pub fn actualizar_sospechas(
    msg: &GossipMessage,
    self_info: &NodoInfo,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) {
    limpiar_sospechas_no_confirmadas(msg, self_info, tabla, logger);
    registrar_sospechas(msg, tabla, logger.clone());
}

pub fn limpiar_sospechas_no_confirmadas(
    msg: &GossipMessage,
    _self_info: &NodoInfo,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) {
    let sospechador = &msg.id_emisor;

    // Sospechas que este nodo (el emisor) tenía sobre otros, según nuestra tabla
    let sospechas_previas: HashSet<_> = tabla
        .sospechas
        .iter()
        .filter_map(|(sospechado, set)| {
            if set.contains(sospechador) {
                Some(sospechado.clone())
            } else {
                None
            }
        })
        .collect();

    for sospechado in sospechas_previas {
        // Si ya no lo marca como PFail, entonces lo perdonó ⇒ se remueve la sospecha
        let sigue_sospechando = msg
            .gossip_section
            .iter()
            .any(|n| n.id == sospechado && n.estado == EstadoNodo::PFail);

        if !sigue_sospechando {
            if let Some(set) = tabla.sospechas.get_mut(&sospechado) {
                set.remove(sospechador);
                if set.is_empty() {
                    tabla.sospechas.remove(&sospechado);
                }

                logger.log_event(format!(
                    "[GOSSIP] Sospecha removida: {} ya no sospecha de {}",
                    sospechador, sospechado
                ));
            }
        }
    }
}

pub fn registrar_sospechas(msg: &GossipMessage, tabla: &mut TablaDeEstado, logger: Arc<Logger>) {
    let sospechador = msg.id_emisor.clone();
    for nodo in &msg.gossip_section {
        if nodo.estado == EstadoNodo::PFail {
            registrar_sospecha(&sospechador, &nodo.id, tabla, &logger);
        }
    }
}

pub fn registrar_sospecha(de: &str, sobre: &str, tabla: &mut TablaDeEstado, logger: &Arc<Logger>) {
    let entry = tabla.sospechas.entry(sobre.to_string()).or_default();
    let inserted = entry.insert(de.to_string());
    if inserted {
        logger.log_event(format!(
            "[GOSSIP] Sospecha registrada: {} sospecha que {} está fallando",
            de, sobre
        ));
    }
}

pub fn actualizar_nodo_desde_gossip(
    nodo_local: &mut NodoInfo,
    nodo_recibido: &NodoInfo,
    id_emisor: &str,
    logger: &Logger,
    es_pong: bool,
) -> u64 {
    nodo_local.flags = nodo_recibido.flags.clone();

    if nodo_recibido.id == id_emisor {
        if es_pong {
            nodo_local.ultimo_pong = timestamp_actual();
        }

        if nodo_local.estado == EstadoNodo::PFail {
            nodo_local.estado = EstadoNodo::Ok;
            logger.log_event(format!(
                "[GOSSIP] Nodo {} fue perdonado (de PFail a Ok)",
                nodo_local.id
            ));
        } else if nodo_local.estado == EstadoNodo::Fail
            && nodo_recibido.rol == RolNodo::Replica(nodo_recibido.id.clone())
        {
            nodo_local.estado = EstadoNodo::Ok;
            logger.log_event(format!(
                "[GOSSIP] Nodo {} fue reincorporado al Cluster",
                nodo_local.id
            ));
        }
    }

    let epoch_local = nodo_local.epoch_manager.get_config_epoch();
    let epoch_remoto = nodo_recibido.epoch_manager.get_config_epoch();

    if epoch_remoto > epoch_local {
        nodo_local.epoch_manager = nodo_recibido.epoch_manager;
        nodo_local.rol = nodo_recibido.rol.clone();
    }

    std::cmp::max(epoch_local, epoch_remoto)
}

fn actualizar_nodo_existente(
    nodo_tabla: &mut NodoInfo,
    nodo_recibido: &NodoInfo,
    id_emisor: &str,
    logger: &Logger,
    es_pong: bool,
) -> u64 {
    let rol_previo = nodo_tabla.rol.clone();

    let epoch_observado =
        actualizar_nodo_desde_gossip(nodo_tabla, nodo_recibido, id_emisor, logger, es_pong);

    if nodo_tabla.rol != rol_previo {
        logger.log_event(format!(
            "[GOSSIP] Nodo {} cambió de rol: {:?} → {:?}",
            nodo_tabla.id, rol_previo, nodo_tabla.rol
        ));
    }

    epoch_observado
}

fn agregar_nuevo_nodo_a_tabla(
    tabla: &mut TablaDeEstado,
    nodo_recibido: &NodoInfo,
    logger: &Logger,
) -> u64 {
    logger.log_event(format!(
        "[GOSSIP] Nodo {} agregado a la tabla de estado",
        nodo_recibido.id
    ));

    tabla
        .nodos
        .insert(nodo_recibido.id.clone(), nodo_recibido.clone());

    nodo_recibido.epoch_manager.get_config_epoch()
}

pub fn actualizar_nodos_en_tabla(
    msg: &GossipMessage,
    tabla: &mut TablaDeEstado,
    logger: &Logger,
    es_pong: bool,
) -> u64 {
    let id_emisor = &msg.id_emisor;
    let mut max_config_epoch_observado = 0;

    for nodo_recibido in &msg.gossip_section {
        let epoch_observado = if let Some(nodo_tabla) = tabla.nodos.get_mut(&nodo_recibido.id) {
            actualizar_nodo_existente(nodo_tabla, nodo_recibido, id_emisor, logger, es_pong)
        } else if nodo_recibido.estado != EstadoNodo::Fail {
            agregar_nuevo_nodo_a_tabla(tabla, nodo_recibido, logger)
        } else {
            0
        };

        max_config_epoch_observado = std::cmp::max(max_config_epoch_observado, epoch_observado);
    }

    max_config_epoch_observado
}

pub fn actualizar_rol_si_master_fallido(
    self_info: &mut NodoInfo,
    tabla: &TablaDeEstado,
    logger: &Logger,
) {
    let RolNodo::Replica(master_id) = &self_info.rol else {
        return;
    };

    let master_info = match tabla.nodos.get(master_id) {
        Some(info) => info,
        None => {
            logger.log_event(format!(
                "[GOSSIP] No se encontró al master {} en la tabla de estados.",
                master_id
            ));
            return;
        }
    };

    if master_info.estado != EstadoNodo::Fail {
        return;
    }

    let hermanos = tabla.obtener_info_de_hermanos(&self_info.slots);

    let mut mejor_master_id = None;
    let mut mejor_config_epoch = self_info.epoch_manager.get_config_epoch();

    for id in hermanos {
        if let Some(nodo) = tabla.nodos.get(&id) {
            if let RolNodo::Master = nodo.rol {
                let epoch = nodo.epoch_manager.get_config_epoch();
                if epoch > mejor_config_epoch {
                    mejor_config_epoch = epoch;
                    mejor_master_id = Some(nodo.id.clone());
                }
            }
        }
    }

    if let Some(nuevo_master_id) = mejor_master_id {
        logger.log_event(format!(
            "[GOSSIP] Nodo {} actualiza su rol: ahora es REPLICA de {} (config_epoch = {})",
            self_info.id, nuevo_master_id, mejor_config_epoch
        ));
        self_info.rol = RolNodo::Replica(nuevo_master_id);
        self_info
            .epoch_manager
            .actualizar_config_epoch_si_mayor(mejor_config_epoch);
    }
}

pub fn actualizar_rol_nodo_sin_master(
    self_info: &mut NodoInfo,
    tabla: &TablaDeEstado,
    logger: &Arc<Logger>,
) {
    match &self_info.rol {
        RolNodo::Replica(master_id) if master_id == &self_info.id => {
            if let Some(master_en_tabla) = tabla.nodos.values().find(|nodo| {
                nodo.estado == EstadoNodo::Ok
                    && matches!(nodo.rol, RolNodo::Master)
                    && nodo.slots == self_info.slots
                    && nodo.id != self_info.id
            }) {
                let nuevo_master_id = master_en_tabla.id.clone();
                self_info.rol = RolNodo::Replica(nuevo_master_id.clone());

                let nuevo_config_epoch = master_en_tabla.epoch_manager.get_config_epoch();
                let nuevo_current_epoch = master_en_tabla.epoch_manager.get_current_epoch();

                self_info
                    .epoch_manager
                    .actualizar_config_epoch_si_mayor(nuevo_config_epoch);
                self_info
                    .epoch_manager
                    .actualizar_current_epoch_si_mayor(nuevo_current_epoch);

                logger.log_event(format!(
                    "[GOSSIP] Nodo {} actualiza su rol a REPLICA de {} (config_epoch = {}, current_epoch = {})",
                    self_info.id, nuevo_master_id, nuevo_config_epoch, nuevo_current_epoch
                ));
            }
        }
        _ => {}
    }
}

pub fn actualizar_rol(self_info: &mut NodoInfo, tabla: &TablaDeEstado, logger: &Arc<Logger>) {
    match &self_info.rol {
        RolNodo::Replica(master_id) if master_id == &self_info.id => {
            actualizar_rol_nodo_sin_master(self_info, tabla, logger);
        }
        _ => {
            actualizar_rol_si_master_fallido(self_info, tabla, logger);
        }
    }
}
