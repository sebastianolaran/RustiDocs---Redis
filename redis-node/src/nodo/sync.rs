use shared::utils::parse_ini;

use crate::nodo::gossip::estado::TablaDeEstado;
use crate::nodo::gossip::mensaje::{EstadoNodo, NodoInfo};
use crate::nodo::gossip::network::enviar_ping_a_nodo;
use crate::nodo::replica_promotion::epoch::EpochManager;
use crate::{Logger, Nodo};

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub fn iniciar_sincronizacion(nodo_arc: Arc<Mutex<Nodo>>, ruta_config: &str) {
    let ruta = ruta_config.to_string();

    thread::spawn(move || {
        let (info, logger) = {
            let nodo = match nodo_arc.lock() {
                Ok(n) => n,
                Err(e) => {
                    eprintln!("[SYNC][ERROR] No se pudo obtener lock de nodo: {}", e);
                    return;
                }
            };
            (Arc::clone(&nodo.info), Arc::clone(&nodo.logger))
        };

        logger.log_event("[SYNC] Iniciando sincronización desde redis.conf...".to_string());

        let info_valor = match obtener_info_local(&info, &logger) {
            Some(i) => i,
            None => return,
        };

        let tabla_temporal = match construir_tabla_temporal(&info_valor.id, &ruta, &logger) {
            Some(t) => t,
            None => {
                logger.log_event("[SYNC][ERROR] Fallo al construir tabla temporal.".to_string());
                return;
            }
        };

        enviar_pings_a_nodos(&info_valor, &tabla_temporal, &logger);
        logger.log_event("[SYNC] Sincronización finalizada.".to_string());

        esperar_y_sincronizar_cluster_map(nodo_arc, logger);
    });
}

fn obtener_info_local(info_arc: &Arc<Mutex<NodoInfo>>, logger: &Arc<Logger>) -> Option<NodoInfo> {
    match info_arc.lock() {
        Ok(g) => Some(g.clone()),
        Err(e) => {
            logger.log_event(format!("[SYNC][ERROR] No se pudo obtener info: {}", e));
            None
        }
    }
}

fn enviar_pings_a_nodos(info: &NodoInfo, tabla: &TablaDeEstado, logger: &Arc<Logger>) {
    for nodo_destino in tabla.nodos.values() {
        logger.log_event(format!("[SYNC] Enviando PING a {}", nodo_destino.id));

        let mut tabla_dummy = TablaDeEstado::default();

        if let Err(err) = enviar_ping_a_nodo(info, nodo_destino, &mut tabla_dummy, logger) {
            logger.log_event(format!(
                "[SYNC][WARN] No se pudo enviar PING a {}: {}",
                nodo_destino.id, err
            ));
        }

        thread::sleep(Duration::from_millis(50));
    }
}

fn construir_tabla_temporal(
    self_id: &str,
    ruta: &str,
    _logger: &Arc<Logger>,
) -> Option<TablaDeEstado> {
    let contents = fs::read_to_string(Path::new(ruta)).ok()?;
    let secciones = parse_ini(&contents);
    let mut tabla = TablaDeEstado::default();

    for mapa in secciones {
        let id = mapa.get("id")?.to_string();
        if id == self_id {
            continue;
        }

        let ip = mapa.get("ip")?.to_string();
        let puerto = mapa.get("port")?.parse().ok()?;
        let puerto_gossip = mapa.get("node_port")?.parse().ok()?;
        let rol = match mapa.get("role").map(|s| s.as_str()) {
            Some("master") => crate::nodo::gossip::mensaje::RolNodo::Master,
            _ => {
                let rep_of = mapa.get("replica_of").cloned().unwrap_or_default();
                crate::nodo::gossip::mensaje::RolNodo::Replica(rep_of)
            }
        };
        let slots_init = mapa.get("slots_init")?.parse().ok()?;
        let slots_end = mapa.get("slots_end")?.parse().ok()?;

        let nodo = NodoInfo {
            id,
            ip,
            puerto,
            puerto_gossip,
            estado: EstadoNodo::Ok,
            ultimo_ping: 0,
            ultimo_pong: 0,
            flags: vec![],
            rol,
            epoch_manager: EpochManager::new(0, 0, 0),
            slots: vec![(slots_init, slots_end)],
        };

        tabla.nodos.insert(nodo.id.clone(), nodo);
    }

    Some(tabla)
}

fn esperar_y_sincronizar_cluster_map(nodo_arc: Arc<Mutex<Nodo>>, logger: Arc<Logger>) {
    let mut reintentos = 0;

    while reintentos < 3 {
        logger.log_event(format!(
            "[SYNC] Esperando tabla de estado con nodos para sincronizar ClusterMap (intento {}/3)...",
            reintentos + 1
        ));

        match nodo_arc.lock() {
            Ok(mut nodo) => {
                let hay_nodos = {
                    match nodo.tabla_estado.lock() {
                        Ok(tabla) => !tabla.nodos.is_empty(),
                        Err(_) => {
                            logger.log_event(
                                "[SYNC][ERROR] No se pudo obtener lock de tabla_estado."
                                    .to_string(),
                            );
                            false
                        }
                    }
                };

                if hay_nodos {
                    nodo.sincronizar_cluster_map();
                    logger.log_event("[SYNC] ClusterMap sincronizado exitosamente.".to_string());
                    return;
                }
            }
            Err(_) => {
                logger.log_event("[SYNC][ERROR] No se pudo obtener lock de nodo.".to_string());
            }
        }

        reintentos += 1;
        thread::sleep(Duration::from_secs(1));
    }

    logger.log_event(
        "[SYNC][WARN] ClusterMap no sincronizado: tabla de estado vacía tras 3 reintentos.".into(),
    );
}
