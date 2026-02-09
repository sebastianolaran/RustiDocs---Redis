use std::sync::{Arc, Mutex};

use logger::Logger;
use shared::protocolo_resp::ValorRESP;

use crate::nodo::{
    gossip::{FailoverAuthAck, GossipMessage, NodoInfo, TipoMensaje, serializar_gossip},
    procesador_cluster::enviador::enviar_mensaje_a_nodo,
    replica_promotion::election::ClusterSim,
};

pub fn construir_mensaje_ack(self_info: &NodoInfo, ack: FailoverAuthAck) -> GossipMessage {
    GossipMessage {
        tipo: TipoMensaje::FailoverAuthAck,
        id_emisor: self_info.id.clone(),
        ip: self_info.ip.clone(),
        puerto: self_info.puerto,
        puerto_gossip: self_info.puerto_gossip,
        flags: self_info.flags.clone(),
        timestamp_ping: 0,
        timestamp_pong: 0,
        gossip_section: vec![],
        failover_auth_request: None,
        failover_auth_ack: Some(ack),
    }
}

pub fn enviar_ack(destino: &NodoInfo, ack_msg: &GossipMessage, logger: &Arc<Logger>) {
    let ack_wrapped = ValorRESP::Array(vec![
        ValorRESP::SimpleString("GOSSIP".to_string()),
        serializar_gossip(ack_msg),
    ]);

    if let Err(e) = enviar_mensaje_a_nodo(destino, &ack_wrapped) {
        logger.log_event(format!(
            "[REPLICA_PROMOTION] Error al enviar ACK a {}: {}",
            destino.id, e
        ));
    } else {
        logger.log_event(format!("[REPLICA_PROMOTION] Enviado ACK a {}", destino.id));
    }
}

pub fn procesar_failover_auth_ack(
    msg: &GossipMessage,
    cluster_sim_arc: Arc<Mutex<Option<ClusterSim>>>,
    self_info_arc: &Arc<Mutex<NodoInfo>>,
    logger: &Arc<Logger>,
) {
    logger.log_event(format!(
        "[REPLICA_PROMOTION] Recibido ACK de voto de {} para elección",
        msg.id_emisor
    ));

    if let Some(ref ack) = msg.failover_auth_ack {
        let sim_lock = match cluster_sim_arc.lock() {
            Ok(lock) => lock,
            Err(e) => {
                logger.log_event(format!(
                    "[REPLICA PROMOTION] Error al bloquear cluster_sim: {}",
                    e
                ));
                return;
            }
        };

        if let Some(ref sim) = *sim_lock {
            let voto_valido = sim.recibir_voto(ack.clone());
            if voto_valido {
                let mut self_info = match self_info_arc.lock() {
                    Ok(lock) => lock,
                    Err(e) => {
                        logger.log_event(format!(
                            "[REPLICA PROMOTION] Error al bloquear self_info: {}",
                            e
                        ));
                        return;
                    }
                };

                let promovido = sim.verificar_y_promoverse_si_corresponde(&mut self_info, logger);
                if promovido {
                    logger.log_event(format!(
                        "[REPLICA PROMOTION] Nodo {} fue promovido a MASTER con epoch {}",
                        self_info.id,
                        self_info.epoch_manager.get_config_epoch()
                    ));
                }
            }
        }
    }
}
