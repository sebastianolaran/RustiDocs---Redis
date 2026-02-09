use crate::nodo::procesador_cluster::procesador_data_replication::procesar_mensaje_data_replication;
use crate::nodo::procesador_cluster::procesador_gossip::procesar_mensaje_gossip;
use crate::nodo::procesador_cluster::procesador_pubsub::procesar_mensaje_pubsub;
// use crate::procesador_cluster::procesador_db::procesar_mensaje_db;
// use crate::procesador_cluster::procesador_replicas::procesar_mensaje_replicas;

use crate::nodo::Nodo;
use shared::protocolo_resp::constructor_resp::ConstructorRESP;
use shared::protocolo_resp::valor_resp::ValorRESP;

pub fn procesar_mensaje_general(valor: ValorRESP, nodo: &mut Nodo) -> Option<ValorRESP> {
    let tipo = match &valor {
        ValorRESP::Array(v) if !v.is_empty() => {
            if let ValorRESP::SimpleString(s) = &v[0] {
                s.as_str()
            } else {
                return Some(ConstructorRESP::error("Primer campo no es string"));
            }
        }
        _ => return Some(ConstructorRESP::error("Formato inválido")),
    };

    match tipo {
        "GOSSIP" => procesar_mensaje_gossip(valor, nodo),
        "PUBSUB" => procesar_mensaje_pubsub(valor, nodo),
        "DATA_REPLICATION" => procesar_mensaje_data_replication(valor, nodo),
        _ => {
            println!("[WARN] Tipo de mensaje desconocido: {}", tipo);
            Some(ConstructorRESP::error("Tipo de mensaje desconocido"))
        }
    }
}
