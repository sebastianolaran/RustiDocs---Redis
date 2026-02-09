use crate::Logger;
use crate::nodo::gossip::common::{
    actualizar_nodos_en_tabla, actualizar_rol, actualizar_sospechas,
};
use crate::nodo::gossip::pong::construir_pong;
use crate::nodo::gossip::{GossipMessage, NodoInfo, TablaDeEstado, TipoMensaje, timestamp_actual};
use std::sync::Arc;

pub fn procesar_ping(
    msg: &GossipMessage,
    self_info: &mut NodoInfo,
    tabla: &mut TablaDeEstado,
    logger: Arc<Logger>,
) -> GossipMessage {
    let max_config_epoch = actualizar_nodos_en_tabla(msg, tabla, &logger, false);

    actualizar_sospechas(msg, self_info, tabla, &logger);

    actualizar_rol(self_info, tabla, &logger);

    self_info
        .epoch_manager
        .actualizar_current_epoch_si_mayor(max_config_epoch);

    construir_pong(self_info, tabla)
}

pub fn construir_ping(self_info: &NodoInfo, tabla: &TablaDeEstado) -> GossipMessage {
    let mut gossip_section: Vec<NodoInfo> = tabla
        .nodos
        .iter()
        .filter(|(_, nodo)| nodo.id != self_info.id)
        .map(|(_, nodo)| nodo.clone())
        .collect();

    gossip_section.push(self_info.clone());

    GossipMessage {
        tipo: TipoMensaje::Ping,
        id_emisor: self_info.id.clone(),
        ip: self_info.ip.clone(),
        puerto: self_info.puerto,
        puerto_gossip: self_info.puerto_gossip,
        flags: self_info.flags.clone(),
        timestamp_ping: timestamp_actual(),
        timestamp_pong: self_info.ultimo_pong,
        gossip_section,
        failover_auth_request: None,
        failover_auth_ack: None,
    }
}
