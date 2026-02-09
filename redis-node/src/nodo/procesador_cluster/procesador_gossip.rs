use crate::nodo::Nodo;
use crate::nodo::gossip::procesador_general::procesar_gossip;
use crate::nodo::gossip::serializer::{deserializar_gossip, serializar_gossip};

use shared::protocolo_resp::constructor_resp::ConstructorRESP;
use shared::protocolo_resp::valor_resp::ValorRESP;

use std::sync::Arc;

pub fn procesar_mensaje_gossip(valor: ValorRESP, nodo: &mut Nodo) -> Option<ValorRESP> {
    // Validar y extraer payload de ["GOSSIP", payload]
    let payload = match valor {
        ValorRESP::Array(mut arr) if arr.len() == 2 => arr.remove(1),
        otro => {
            println!("[ERROR] Mensaje GOSSIP mal formado: {:?}", otro);
            return Some(ConstructorRESP::error("Mensaje GOSSIP mal formado"));
        }
    };

    // Deserializar mensaje gossip
    let msg = match deserializar_gossip(&payload) {
        Ok(m) => m,
        Err(e) => {
            println!("[DEBUG] Payload recibido para deserializar: {:?}", payload);
            println!("[ERROR] Fallo al deserializar GossipMessage: {}", e);
            return Some(ConstructorRESP::error(&format!("GOSSIP inválido: {}", e)));
        }
    };

    // Ejecutar lógica del mensaje gossip
    let respuesta = procesar_gossip(
        &msg,
        Arc::clone(&nodo.tabla_estado),
        Arc::clone(&nodo.info),
        Arc::clone(&nodo.cluster_sim),
        &nodo.logger,
    );

    respuesta.map(|r| {
        ConstructorRESP::array(&[
            ValorRESP::SimpleString("GOSSIP".to_string()),
            serializar_gossip(&r),
        ])
    })
}
