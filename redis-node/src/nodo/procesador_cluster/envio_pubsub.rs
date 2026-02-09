use crate::nodo::gossip::estado::TablaDeEstado;
use crate::nodo::gossip::mensaje::EstadoNodo;
use crate::nodo::gossip::mensaje::NodoInfo;
use crate::nodo::procesador_cluster::enviador::enviar_mensaje_a_nodo;
use shared::protocolo_resp::{ConstructorRESP, ValorRESP};

/// Propaga un PUBLISH a todos los nodos del cluster.
pub fn propagar_publish_a_nodos(
    info: &NodoInfo,
    tabla: &TablaDeEstado,
    canal: &str,
    mensaje_texto: &str,
) {
    let mensaje = ConstructorRESP::array(&[
        ValorRESP::BulkString("PUBLISH".to_string()),
        ValorRESP::BulkString(canal.to_string()),
        ValorRESP::BulkString(mensaje_texto.to_string()),
    ]);
    propagar_a_otros_nodos(info, tabla, &mensaje);
}

/// Envuelve un mensaje de pubsub con encabezado para envío inter-nodo.
pub fn wrap_pubsub(valor: ValorRESP) -> ValorRESP {
    ValorRESP::Array(vec![ValorRESP::SimpleString("PUBSUB".to_string()), valor])
}

fn propagar_a_otros_nodos(info: &NodoInfo, tabla: &TablaDeEstado, mensaje: &ValorRESP) {
    let mensaje_envoltorio = wrap_pubsub(mensaje.clone());
    for (id, nodo) in tabla.nodos.iter() {
        if nodo.estado == EstadoNodo::Fail || id == &info.id {
            continue;
        }
        let _ = enviar_mensaje_a_nodo(nodo, &mensaje_envoltorio);
    }
}
