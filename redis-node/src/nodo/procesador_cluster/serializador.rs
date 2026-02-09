use crate::nodo::gossip::serializer::{deserializar_gossip, serializar_gossip};
use crate::nodo::procesador_cluster::mensaje::{MensajeCluster, OperacionDB, TipoPubSub};
use shared::protocolo_resp::valor_resp::ValorRESP;

pub fn serializar_mensaje_cluster(m: &MensajeCluster) -> ValorRESP {
    match m {
        MensajeCluster::Gossip(g) => serializar_gossip(g),

        MensajeCluster::FailoverAuthRequest {
            id_replica,
            master_id,
            current_epoch,
            config_epoch_master,
        } => ValorRESP::Array(vec![
            ValorRESP::SimpleString("AUTH_REQ".to_string()),
            ValorRESP::SimpleString(id_replica.clone()),
            ValorRESP::SimpleString(master_id.clone()),
            ValorRESP::Integer(*current_epoch as i64),
            ValorRESP::Integer(*config_epoch_master as i64),
        ]),

        MensajeCluster::FailoverAuthAck {
            id_master,
            id_replica,
            epoch_voto,
            timestamp_ping_master,
        } => ValorRESP::Array(vec![
            ValorRESP::SimpleString("AUTH_ACK".to_string()),
            ValorRESP::SimpleString(id_master.clone()),
            ValorRESP::SimpleString(id_replica.clone()),
            ValorRESP::Integer(*epoch_voto as i64),
            ValorRESP::Integer(*timestamp_ping_master as i64),
        ]),

        MensajeCluster::PubSub {
            tipo,
            canal,
            payload,
            origen,
        } => {
            let tipo_str = match tipo {
                TipoPubSub::Publish => "PUBLISH",
                TipoPubSub::Subscribe => "SUB",
                TipoPubSub::Unsubscribe => "UNSUB",
            };

            let payload_valor = match payload {
                Some(p) => ValorRESP::SimpleString(p.clone()),
                None => ValorRESP::Null,
            };

            ValorRESP::Array(vec![
                ValorRESP::SimpleString("PUBSUB".to_string()),
                ValorRESP::SimpleString(tipo_str.to_string()),
                ValorRESP::SimpleString(canal.clone()),
                payload_valor,
                ValorRESP::SimpleString(origen.clone()),
            ])
        }

        MensajeCluster::ReplicacionDB {
            operacion,
            clave,
            valor,
            ttl,
        } => {
            let op_str = match operacion {
                OperacionDB::Set => "SET",
                OperacionDB::Del => "DEL",
                OperacionDB::FlushAll => "FLUSHALL",
                OperacionDB::Expire => "EXPIRE",
            };

            let clave_valor = match clave {
                Some(k) => ValorRESP::SimpleString(k.clone()),
                None => ValorRESP::Null,
            };

            let valor_valor = match valor {
                Some(v) => ValorRESP::SimpleString(v.clone()),
                None => ValorRESP::Null,
            };

            let ttl_valor = match ttl {
                Some(t) => ValorRESP::Integer(*t as i64),
                None => ValorRESP::Null,
            };

            ValorRESP::Array(vec![
                ValorRESP::SimpleString("REPLICA".to_string()),
                ValorRESP::SimpleString(op_str.to_string()),
                clave_valor,
                valor_valor,
                ttl_valor,
            ])
        }
    }
}

pub fn deserializar_mensaje_cluster(v: &ValorRESP) -> Result<MensajeCluster, String> {
    match v {
        ValorRESP::Array(valores) if !valores.is_empty() => match &valores[0] {
            ValorRESP::SimpleString(s) if s == "AUTH_REQ" => {
                if valores.len() != 5 {
                    return Err("AUTH_REQ mal formado".to_string());
                }
                let id_replica = extraer_str(&valores[1])?;
                let master_id = extraer_str(&valores[2])?;
                let current_epoch = extraer_entero(&valores[3])?;
                let config_epoch_master = extraer_entero(&valores[4])?;
                Ok(MensajeCluster::FailoverAuthRequest {
                    id_replica,
                    master_id,
                    current_epoch: current_epoch as u64,
                    config_epoch_master: config_epoch_master as u64,
                })
            }
            ValorRESP::SimpleString(s) if s == "AUTH_ACK" => {
                if valores.len() != 5 {
                    return Err("AUTH_ACK mal formado".to_string());
                }
                let id_master = extraer_str(&valores[1])?;
                let id_replica = extraer_str(&valores[2])?;
                let epoch_voto = extraer_entero(&valores[3])?;
                let timestamp_ping_master = extraer_entero(&valores[4])?;
                Ok(MensajeCluster::FailoverAuthAck {
                    id_master,
                    id_replica,
                    epoch_voto: epoch_voto as u64,
                    timestamp_ping_master: timestamp_ping_master as u64,
                })
            }
            ValorRESP::SimpleString(s) if s == "PUBSUB" => {
                if valores.len() != 5 {
                    return Err("PUBSUB mal formado".to_string());
                }
                let tipo = match extraer_str(&valores[1])?.as_str() {
                    "PUBLISH" => TipoPubSub::Publish,
                    "SUB" => TipoPubSub::Subscribe,
                    "UNSUB" => TipoPubSub::Unsubscribe,
                    _ => return Err("TipoPubSub inválido".to_string()),
                };
                Ok(MensajeCluster::PubSub {
                    tipo,
                    canal: extraer_str(&valores[2])?,
                    payload: Some(extraer_str(&valores[3])?),
                    origen: extraer_str(&valores[4])?,
                })
            }
            ValorRESP::SimpleString(s) if s == "REPLICA" => {
                if valores.len() != 5 {
                    return Err("REPLICA mal formado".to_string());
                }
                let operacion = match extraer_str(&valores[1])?.as_str() {
                    "SET" => OperacionDB::Set,
                    "DEL" => OperacionDB::Del,
                    "FLUSHALL" => OperacionDB::FlushAll,
                    "EXPIRE" => OperacionDB::Expire,
                    _ => return Err("OperacionDB inválida".to_string()),
                };
                let clave = extraer_str(&valores[2])?;
                let valor = extraer_str(&valores[3])?;
                let ttl = match &valores[4] {
                    ValorRESP::Integer(n) => Some(*n as u64),
                    ValorRESP::Null => None,
                    _ => return Err("TTL inválido".to_string()),
                };
                Ok(MensajeCluster::ReplicacionDB {
                    operacion,
                    clave: Some(clave),
                    valor: Some(valor),
                    ttl,
                })
            }
            _ => deserializar_gossip(v).map(MensajeCluster::Gossip),
        },
        _ => Err("MensajeCluster mal formado: se esperaba Array".to_string()),
    }
}

fn extraer_str(v: &ValorRESP) -> Result<String, String> {
    match v {
        ValorRESP::SimpleString(s) => Ok(s.clone()),
        _ => Err("Se esperaba SimpleString".to_string()),
    }
}

fn extraer_entero(v: &ValorRESP) -> Result<i64, String> {
    match v {
        ValorRESP::Integer(n) => Ok(*n),
        _ => Err("Se esperaba Entero".to_string()),
    }
}
