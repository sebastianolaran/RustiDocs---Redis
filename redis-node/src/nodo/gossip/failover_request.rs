use std::sync::{Arc, Mutex};

use logger::Logger;

use crate::nodo::{
    gossip::{
        EstadoNodo, FailoverAuthRequest, GossipMessage, NodoInfo, TablaDeEstado,
        failover_ack::{construir_mensaje_ack, enviar_ack},
    },
    replica_promotion::vote::manejar_solicitud_de_voto,
};

pub fn procesar_failover_auth_request(
    msg: &GossipMessage,
    tabla_arc: &Arc<Mutex<TablaDeEstado>>,
    self_info_arc: &Arc<Mutex<NodoInfo>>,
    logger: &Arc<Logger>,
) -> Option<GossipMessage> {
    let tabla_guard = match tabla_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!(
                "[REPLICA PROMOTION] Error al bloquear tabla: {}",
                e
            ));
            return None;
        }
    };

    let mut self_info_guard = match self_info_arc.lock() {
        Ok(guard) => guard,
        Err(e) => {
            logger.log_event(format!(
                "[REPLICA PROMOTION] Error al bloquear self_info: {}",
                e
            ));
            return None;
        }
    };

    if let Some(ref auth_req) = msg.failover_auth_request {
        log_auth_request(auth_req, logger);

        let master_en_fail = hay_master_fallado(&tabla_guard);

        if let Some(ack) = manejar_solicitud_de_voto(
            &mut self_info_guard,
            auth_req.clone(),
            master_en_fail,
            logger,
        ) {
            if let Some(destino) = tabla_guard.nodos.get(&msg.id_emisor).cloned() {
                let ack_msg = construir_mensaje_ack(&self_info_guard, ack);
                enviar_ack(&destino, &ack_msg, logger);
            } else {
                logger.log_event(format!(
                    "[REPLICA PROMOTION] No se encontró información del nodo solicitante {} en la tabla de estado. No se envía ACK.",
                    msg.id_emisor
                ));
            }
        }
    }

    None
}

pub fn log_auth_request(auth_req: &FailoverAuthRequest, logger: &Arc<Logger>) {
    logger.log_event(format!(
        "[REPLICA_PROMOTION] Recibido FailoverAuthRequest desde {} para master {} (epoch {}, config epoch {})",
        auth_req.replica_id, auth_req.master_id, auth_req.current_epoch, auth_req.config_epoch
    ));
}

pub fn hay_master_fallado(tabla: &TablaDeEstado) -> bool {
    tabla
        .nodos
        .values()
        .any(|n| n.es_master() && n.estado == EstadoNodo::Fail)
}
