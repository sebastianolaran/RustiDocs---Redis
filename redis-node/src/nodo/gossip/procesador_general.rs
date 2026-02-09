use crate::Logger;
use crate::nodo::gossip::estado::TablaDeEstado;
use crate::nodo::gossip::fail::procesar_fail;
use crate::nodo::gossip::failover_ack::procesar_failover_auth_ack;
use crate::nodo::gossip::failover_request::procesar_failover_auth_request;
use crate::nodo::gossip::mensaje::{GossipMessage, NodoInfo, TipoMensaje};
use crate::nodo::gossip::ping::procesar_ping;
use crate::nodo::gossip::pong::procesar_pong;
use crate::nodo::gossip::serializer::serializar_gossip;
use crate::nodo::procesador_cluster::enviador::enviar_mensaje_a_nodo;
use crate::nodo::replica_promotion::election::ClusterSim;
use shared::protocolo_resp::valor_resp::ValorRESP;
use std::sync::{Arc, Mutex};

pub fn procesar_gossip(
    msg: &GossipMessage,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    self_info_arc: Arc<Mutex<NodoInfo>>,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    logger: &Arc<Logger>,
) -> Option<GossipMessage> {
    match msg.tipo {
        TipoMensaje::FailoverAuthRequest => {
            procesar_failover_auth_request(msg, &tabla_arc, &self_info_arc, logger);
            None
        }
        TipoMensaje::FailoverAuthAck => {
            procesar_failover_auth_ack(msg, cluster_sim_arc, &self_info_arc, logger);
            None
        }
        TipoMensaje::Ping => procesar_ping_y_enviar_pong(msg, &tabla_arc, &self_info_arc, logger),
        TipoMensaje::Pong => {
            let mut tabla = match tabla_arc.lock() {
                Ok(guard) => guard,
                Err(e) => {
                    logger.log_event(format!("[GOSSIP] Error al bloquear tabla para PONG: {}", e));
                    return None;
                }
            };

            let mut self_info = match self_info_arc.lock() {
                Ok(guard) => guard,
                Err(e) => {
                    logger.log_event(format!(
                        "[GOSSIP] Error al bloquear self_info para PONG: {}",
                        e
                    ));
                    return None;
                }
            };

            procesar_pong(msg, &mut self_info, &mut tabla, Arc::clone(logger));
            None
        }
        TipoMensaje::Fail => {
            logger.log_event(format!(
                "[GOSSIP] Recibido FAIL desde nodo {}",
                msg.id_emisor
            ));
            procesar_fail(
                msg,
                tabla_arc,
                self_info_arc,
                cluster_sim_arc,
                Arc::clone(logger),
            );
            None
        }
    }
}

fn procesar_ping_y_enviar_pong(
    msg: &GossipMessage,
    tabla_arc: &Arc<Mutex<TablaDeEstado>>,
    self_info_arc: &Arc<Mutex<NodoInfo>>,
    logger: &Arc<Logger>,
) -> Option<GossipMessage> {
    let mut tabla = match tabla_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!("[GOSSIP] Error al bloquear tabla para PING: {}", e));
            return None;
        }
    };

    let mut self_info = match self_info_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!(
                "[GOSSIP] Error al bloquear self_info para PING: {}",
                e
            ));
            return None;
        }
    };

    let respuesta = procesar_ping(msg, &mut self_info, &mut tabla, Arc::clone(logger));

    let destino = match msg.gossip_section.iter().find(|n| n.id == msg.id_emisor) {
        Some(nodo_emisor) => nodo_emisor.clone(),
        None => {
            logger.log_event(format!(
                "[GOSSIP] No se encontró NodoInfo del emisor {} en gossip_section",
                msg.id_emisor
            ));
            return None;
        }
    };

    let gossip_wrapped = ValorRESP::Array(vec![
        ValorRESP::SimpleString("GOSSIP".to_string()),
        serializar_gossip(&respuesta),
    ]);

    if let Err(e) = enviar_mensaje_a_nodo(&destino, &gossip_wrapped) {
        logger.log_event(format!(
            "[GOSSIP] Error al enviar PONG a nodo {} : {}",
            destino.id, e
        ));
    }

    None
}
