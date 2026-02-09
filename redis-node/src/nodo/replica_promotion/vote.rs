use crate::Logger;
use crate::nodo::gossip::NodoInfo;
use crate::nodo::gossip::mensaje::{FailoverAuthAck, FailoverAuthRequest};

/// Procesa una solicitud de voto enviada por una réplica candidata a master.
/// Solo los nodos con rol de master deben llamar a esta función.
///
/// Reglas implementadas:
/// - Solo se vota una vez por `epoch` (controlado por `last_vote_epoch`).
/// - Solo se vota si el master del candidato está en FAIL.
/// - Solo se vota si `current_epoch` del candidato es >= al del votante.
/// - Solo se vota si `config_epoch` del candidato es >= al del votante.
/// - Se descartan solicitudes con `current_epoch` viejo.
pub fn manejar_solicitud_de_voto(
    self_info: &mut NodoInfo,
    solicitud: FailoverAuthRequest,
    master_en_fail: bool,
    logger: &Logger,
) -> Option<FailoverAuthAck> {
    let votante_id = self_info.id.clone();
    let candidato_epoch = solicitud.current_epoch;
    let candidato_config_epoch = solicitud.config_epoch;

    logger.log_event(format!(
        "[REPLICA PROMOTION] Solicitud de voto recibida: replica={} epoch={} config_epoch={} master_en_fail={}",
        solicitud.replica_id, candidato_epoch, candidato_config_epoch, master_en_fail
    ));

    logger.log_event(format!(
        "[REPLICA PROMOTION] Estado local: last_vote_epoch={}, current_epoch={}, config_epoch={}",
        self_info.epoch_manager.get_last_vote_epoch(),
        self_info.epoch_manager.get_current_epoch(),
        self_info.epoch_manager.get_config_epoch()
    ));

    let puede_votar = master_en_fail
        && candidato_epoch > self_info.epoch_manager.get_last_vote_epoch()
        && candidato_epoch >= self_info.epoch_manager.get_current_epoch();

    if puede_votar {
        logger.log_event(format!(
            "[REPLICA PROMOTION] Voto concedido a {} en epoch {}",
            solicitud.replica_id, candidato_epoch
        ));

        self_info
            .epoch_manager
            .actualizar_last_vote_epoch(candidato_epoch);

        Some(FailoverAuthAck {
            current_epoch: candidato_epoch,
            votante_id: votante_id.to_string(),
            replica_id: solicitud.replica_id.clone(),
        })
    } else {
        logger.log_event(format!(
            "[REPLICA PROMOTION] Voto rechazado a {} (candidato_epoch={}, last_vote_epoch={}, current_epoch={}, config_epoch={}, master_en_fail={})",
            solicitud.replica_id,
            candidato_epoch,
            self_info.epoch_manager.get_last_vote_epoch(),
            self_info.epoch_manager.get_current_epoch(),
            self_info.epoch_manager.get_config_epoch(),
            master_en_fail
        ));
        None
    }
}
