use super::estado::TablaDeEstado;
use super::mensaje::{GossipMessage, NodoInfo};
use crate::Logger;
use crate::nodo::gossip::common::{
    actualizar_nodos_en_tabla, actualizar_rol, actualizar_sospechas,
};
use std::sync::Arc;

pub fn procesar_pong(
    msg: &GossipMessage,
    self_info: &mut NodoInfo,
    tabla: &mut TablaDeEstado,
    logger: Arc<Logger>,
) {
    let max_config_epoch = actualizar_nodos_en_tabla(msg, tabla, &logger, true);

    actualizar_sospechas(msg, self_info, tabla, &logger);

    self_info
        .epoch_manager
        .actualizar_current_epoch_si_mayor(max_config_epoch);

    actualizar_rol(self_info, tabla, &logger);
}

pub fn construir_pong(self_info: &NodoInfo, tabla: &TablaDeEstado) -> GossipMessage {
    let mut gossip_section: Vec<NodoInfo> = tabla
        .nodos
        .iter()
        .filter(|(_, nodo)| nodo.id != self_info.id)
        .map(|(_, nodo)| nodo.clone())
        .collect();

    gossip_section.push(self_info.clone());

    GossipMessage::nuevo_pong_con_gossip(self_info, gossip_section)
}
