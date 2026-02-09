use crate::nodo::gossip::estado::TablaDeEstado;
use crate::nodo::gossip::mensaje::EstadoNodo;
use crate::nodo::gossip::mensaje::NodoInfo;
use crate::nodo::procesador_cluster::enviador::enviar_mensaje_a_nodo;
use shared::protocolo_resp::{ConstructorRESP, ValorRESP};

/// Propaga un comando de persistencia a las replicas
pub fn propagar_persistencia_a_replicas(
    info: &NodoInfo,
    tabla: &TablaDeEstado,
    items: &[ValorRESP],
    id_replicas: Vec<&String>,
) {
    for (id, nodo) in tabla.nodos.iter() {
        if nodo.estado == EstadoNodo::Fail || id == &info.id || !id_replicas.contains(&id) {
            continue;
        }

        let mensaje_resp = ConstructorRESP::array(items);
        let mensaje_envoltorio = wrap_data_replication(mensaje_resp);

        let _ = enviar_mensaje_a_nodo(nodo, &mensaje_envoltorio);
    }
}

/// Envuelve mensaje de replicar datos con encabezado para envío inter-nodo.
pub fn wrap_data_replication(valor: ValorRESP) -> ValorRESP {
    ValorRESP::Array(vec![
        ValorRESP::SimpleString("DATA_REPLICATION".to_string()),
        valor,
    ])
}
