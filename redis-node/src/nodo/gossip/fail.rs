use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use logger::Logger;
use shared::protocolo_resp::ValorRESP;

use crate::nodo::{
    gossip::{
        EstadoNodo, FailoverAuthRequest, GossipMessage, NodoInfo, RolNodo, TablaDeEstado,
        TipoMensaje, timestamp_actual, wrap_gossip,
    },
    procesador_cluster::enviador::enviar_mensaje_a_nodo,
    replica_promotion::election::ClusterSim,
};

fn marcar_fail(
    nodo: &NodoInfo,
    msg: &GossipMessage,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) {
    let id = &nodo.id;

    match tabla.nodos.get_mut(id) {
        Some(info) => {
            if info.estado != EstadoNodo::Fail {
                info.estado = EstadoNodo::Fail;
                logger.log_event(format!(
                    "[GOSSIP] Nodo {} marcado como FAIL por reporte de {}",
                    id, msg.id_emisor
                ));
            }
        }
        None => {
            tabla.nodos.insert(id.clone(), nodo.clone());
            logger.log_event(format!(
                "[GOSSIP] Nodo {} desconocido agregado como FAIL por reporte de {}",
                id, msg.id_emisor
            ));
        }
    }

    tabla.sospechas.remove(id);
}

fn enviar_auth_request_a_masters(
    tabla_arc: &Arc<Mutex<TablaDeEstado>>,
    mensaje: &ValorRESP,
    logger: &Logger,
) {
    let tabla = match tabla_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!(
                "[REPLICA PROMOTION] Error al bloquear mutex de tabla: {}",
                e
            ));
            return;
        }
    };

    for nodo in tabla.nodos.values() {
        if let RolNodo::Master = nodo.rol {
            if nodo.estado != EstadoNodo::Fail {
                if let Err(e) = enviar_mensaje_a_nodo(nodo, mensaje) {
                    logger.log_event(format!(
                        "[REPLICA PROMOTION] Error al enviar AUTHREQ a master {}: {}",
                        nodo.id, e
                    ));
                }
            }
        }
    }
}

fn verificar_si_debe_iniciar_eleccion(
    self_info: &NodoInfo,
    id_master_fail: &str,
    logger: &Logger,
) -> bool {
    let ya_no_soy_replica_del_master_fallido = match &self_info.rol {
        RolNodo::Replica(master_id) => master_id != id_master_fail,
        _ => true,
    };

    if ya_no_soy_replica_del_master_fallido {
        logger.log_event(format!(
            "[REPLICA PROMOTION] Nodo {} aborta elección: ya no es réplica del nodo {}",
            self_info.id, id_master_fail
        ));
        return false;
    }

    true
}

fn iniciar_eleccion_thread(
    id_master_fail: String,
    delay_ms: u64,
    self_info_arc: Arc<Mutex<NodoInfo>>,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    logger: Arc<Logger>,
) {
    let tabla_arc_clone = Arc::clone(&tabla_arc);
    let self_info_arc_clone = Arc::clone(&self_info_arc);
    let cluster_sim_arc_clone = Arc::clone(&cluster_sim_arc);
    let logger_clone = Arc::clone(&logger);

    thread::spawn(move || {
        thread::sleep(Duration::from_millis(delay_ms));

        let tabla_guard = match tabla_arc_clone.lock() {
            Ok(guard) => guard,
            Err(e) => {
                logger_clone.log_event(format!(
                    "[REPLICA PROMOTION] Error al bloquear tabla: {}",
                    e
                ));
                return;
            }
        };

        let mut self_info_guard = match self_info_arc_clone.lock() {
            Ok(guard) => guard,
            Err(e) => {
                logger_clone.log_event(format!(
                    "[REPLICA PROMOTION] Error al bloquear self_info: {}",
                    e
                ));
                return;
            }
        };

        if !verificar_si_debe_iniciar_eleccion(&self_info_guard, &id_master_fail, &logger_clone) {
            return;
        }

        let new_epoch = self_info_guard
            .epoch_manager
            .incrementar_current_epoch_y_obtener();
        let config_epoch = self_info_guard.epoch_manager.get_config_epoch();

        logger_clone.log_event(format!(
            "[REPLICA PROMOTION] Epoch incrementado a {}",
            new_epoch
        ));

        let total_masters_vivos = tabla_guard
            .nodos
            .values()
            .filter(|n| matches!(n.rol, RolNodo::Master) && n.estado != EstadoNodo::Fail)
            .count();

        drop(tabla_guard);
        drop(self_info_guard);

        match cluster_sim_arc_clone.lock() {
            Ok(mut sim_guard) => {
                *sim_guard = Some(ClusterSim::new(
                    new_epoch,
                    total_masters_vivos,
                    config_epoch,
                ));
            }
            Err(e) => {
                logger_clone.log_event(format!(
                    "[REPLICA PROMOTION] Error al bloquear cluster_sim: {}",
                    e
                ));
                return;
            }
        }

        let self_info_guard = match self_info_arc_clone.lock() {
            Ok(guard) => guard,
            Err(e) => {
                logger_clone.log_event(format!(
                    "[REPLICA PROMOTION] Error al re-bloquear self_info: {}",
                    e
                ));
                return;
            }
        };

        logger_clone.log_event(format!(
            "[REPLICA PROMOTION] Nodo {} inicia elección con epoch {} (config_epoch={})",
            self_info_guard.id, new_epoch, config_epoch
        ));

        let authreq = construir_failover_auth_request(
            &self_info_guard,
            &id_master_fail,
            new_epoch,
            config_epoch,
        );

        let mensaje = wrap_gossip(&authreq);

        enviar_auth_request_a_masters(&tabla_arc_clone, &mensaje, &logger_clone);
    });
}

fn calcular_delay_eleccion(replica_rank: usize) -> u64 {
    let delay_base = 100;
    let delay_rand = rand::random::<u64>() % 500;
    delay_base + delay_rand + (replica_rank as u64 * 1000)
}

pub fn intentar_iniciar_eleccion(
    id_master_fail: String,
    self_info_arc: Arc<Mutex<NodoInfo>>,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    logger: Arc<Logger>,
) {
    let tabla_guard = match tabla_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!(
                "[REPLICA PROMOTION] Error al bloquear mutex de tabla: {}",
                e
            ));
            return;
        }
    };

    let self_info_guard = match self_info_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!(
                "[REPLICA PROMOTION] Error al bloquear mutex de self_info: {}",
                e
            ));
            return;
        }
    };

    if !verificar_si_debe_iniciar_eleccion(&self_info_guard, &id_master_fail, &logger) {
        return;
    }

    let replica_rank = calcular_replica_rank(&tabla_guard, &id_master_fail, &self_info_guard.id);
    drop(tabla_guard);
    drop(self_info_guard);

    let delay = calcular_delay_eleccion(replica_rank);
    iniciar_eleccion_thread(
        id_master_fail,
        delay,
        self_info_arc,
        tabla_arc,
        cluster_sim_arc,
        logger,
    );
}

fn calcular_replica_rank(tabla: &TablaDeEstado, id_master_fail: &str, self_id: &str) -> usize {
    let mut hermanas: Vec<_> = tabla
        .nodos
        .values()
        .filter(|n| matches!(n.rol, RolNodo::Replica(ref master_id) if master_id == id_master_fail))
        .map(|n| n.id.clone())
        .collect();

    hermanas.sort();

    hermanas.iter().position(|id| id == self_id).unwrap_or(0)
}

fn construir_failover_auth_request(
    self_info: &NodoInfo,
    id_master_fail: &str,
    current_epoch: u64,
    config_epoch: u64,
) -> GossipMessage {
    GossipMessage {
        tipo: TipoMensaje::FailoverAuthRequest,
        id_emisor: self_info.id.clone(),
        ip: self_info.ip.clone(),
        puerto: self_info.puerto,
        puerto_gossip: self_info.puerto_gossip,
        flags: self_info.flags.clone(),
        timestamp_ping: timestamp_actual(),
        timestamp_pong: 0,
        gossip_section: vec![],
        failover_auth_request: Some(FailoverAuthRequest {
            replica_id: self_info.id.clone(),
            master_id: id_master_fail.to_string(),
            current_epoch,
            config_epoch,
        }),
        failover_auth_ack: None,
    }
}

fn evaluar_promocion_si_es_replicade(
    master_id: &str,
    nodo_en_fail: &NodoInfo,
    self_id: &str,
    self_info_arc: Arc<Mutex<NodoInfo>>,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    logger: Arc<Logger>,
) {
    if master_id == nodo_en_fail.id {
        logger.log_event(format!(
            "[REPLICA PROMOTION] Master {} está en FAIL, nodo {} evaluará si debe promoverse...",
            master_id, self_id
        ));

        intentar_iniciar_eleccion(
            nodo_en_fail.id.clone(),
            self_info_arc,
            tabla_arc,
            cluster_sim_arc,
            logger,
        );
    } else {
        logger.log_event(format!(
            "[DEBUG] Nodo {} no inicia elección porque el nodo en FAIL ({}) no es su master actual ({})",
            self_id, nodo_en_fail.id, master_id
        ));
    }
}

fn manejar_fail_de_nodo(
    nodo: &NodoInfo,
    msg: &GossipMessage,
    self_info_arc: Arc<Mutex<NodoInfo>>,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    logger: Arc<Logger>,
) {
    {
        let mut tabla_guard = match tabla_arc.lock() {
            Ok(guard) => guard,
            Err(e) => {
                logger.log_event(format!(
                    "[FAIL HANDLER] Error al bloquear mutex de tabla: {}",
                    e
                ));
                return;
            }
        };
        marcar_fail(nodo, msg, &mut tabla_guard, &logger);
    }

    let (self_id, self_rol) = {
        match self_info_arc.lock() {
            Ok(self_info_guard) => (self_info_guard.id.clone(), self_info_guard.rol.clone()),
            Err(e) => {
                logger.log_event(format!(
                    "[FAIL HANDLER] Error al bloquear mutex de self_info: {}",
                    e
                ));
                return;
            }
        }
    };

    match self_rol {
        RolNodo::Replica(master_id) => {
            logger.log_event(format!(
                "[DEBUG] Nodo {} es REPLICA de {}, nodo en FAIL: {}",
                self_id, master_id, nodo.id
            ));

            evaluar_promocion_si_es_replicade(
                &master_id,
                nodo,
                &self_id,
                Arc::clone(&self_info_arc),
                Arc::clone(&tabla_arc),
                Arc::clone(&cluster_sim_arc),
                Arc::clone(&logger),
            );
        }
        _ => logger.log_event(format!(
            "[DEBUG] Nodo {} no inicia elección porque no es una réplica (rol actual: {:?})",
            self_id, self_rol
        )),
    }
}

pub fn procesar_fail(
    msg: &GossipMessage,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    self_info_arc: Arc<Mutex<NodoInfo>>,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    logger: Arc<Logger>,
) {
    for nodo in &msg.gossip_section {
        if nodo.estado == EstadoNodo::Fail {
            manejar_fail_de_nodo(
                nodo,
                msg,
                Arc::clone(&self_info_arc),
                Arc::clone(&tabla_arc),
                Arc::clone(&cluster_sim_arc),
                Arc::clone(&logger),
            );
        }
    }
}
