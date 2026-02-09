use super::estado::{TablaDeEstado, marcar_como_pfail};
use super::mensaje::{GossipMessage, NodoInfo};
use super::serializer::wrap_gossip;
use crate::Logger;
use crate::nodo::gossip::ping::construir_ping;
use crate::nodo::procesador_cluster::enviador::enviar_mensaje_a_nodo;

use std::sync::Arc;

pub fn enviar_fail_a_todos(self_info: &NodoInfo, tabla: &TablaDeEstado, mensaje: &GossipMessage) {
    let valor_resp = wrap_gossip(mensaje);
    let id_fallido = mensaje.gossip_section.first().map(|n| &n.id);

    for (id, nodo) in &tabla.nodos {
        if id == &self_info.id || Some(id) == id_fallido {
            continue;
        }

        match enviar_mensaje_a_nodo(nodo, &valor_resp) {
            Ok(_) => println!("[GOSSIP] Enviado FAIL a nodo {}", id),
            Err(e) => eprintln!("[GOSSIP] Error al enviar FAIL a nodo {}: {}", id, e),
        }
    }
}

pub fn enviar_ping_a_nodo(
    self_info: &NodoInfo,
    destino: &NodoInfo,
    tabla: &mut TablaDeEstado,
    logger: &Arc<Logger>,
) -> Result<(), String> {
    let msg = construir_ping(self_info, tabla);
    let valor_resp = wrap_gossip(&msg);

    // logger.log_event(format!(
    //     "[GOSSIP] Enviando PING a nodo {}",
    //     destino.id
    // ));

    match enviar_mensaje_a_nodo(destino, &valor_resp) {
        Ok(_) => Ok(()),
        Err(err) => {
            eprintln!("[GOSSIP] Error al enviar PING a {}: {}", destino.id, err);

            if let Some(nodo) = tabla.nodos.get_mut(&destino.id) {
                logger.log_event(format!(
                    "[GOSSIP] Falló envío de PING a {} por error de conexión → marcado como PFAIL. Error: {}",
                    nodo.id, err
                ));
                marcar_como_pfail(nodo);
            }

            Err(err)
        }
    }
}
