use crate::nodo::replica_promotion::epoch::EpochManager;

use super::mensaje::{FailoverAuthAck, FailoverAuthRequest, RolNodo};
use super::{EstadoNodo, GossipMessage, NodoInfo, TipoMensaje};
use shared::protocolo_resp::{ConstructorRESP, ValorRESP};

pub fn wrap_gossip(msg: &GossipMessage) -> ValorRESP {
    let serialized = serializar_gossip(msg);

    if let ValorRESP::Array(ref arr) = serialized {
        if arr.len() != 10 {
            let ultimos: Vec<&ValorRESP> = arr.iter().rev().take(3).collect();
            for (i, v) in ultimos.iter().rev().enumerate() {
                println!(" - [{}] {}", arr.len() - 3 + i, valor_a_string(Some(v)));
            }
        }
    }

    ConstructorRESP::array(&[ValorRESP::SimpleString("GOSSIP".to_string()), serialized])
}

/// Helper para convertir un Option<&ValorRESP> en String representativa
fn valor_a_string(v: Option<&ValorRESP>) -> String {
    match v {
        Some(ValorRESP::SimpleString(s)) => format!("SimpleString({})", s),
        Some(ValorRESP::BulkString(s)) => format!("BulkString({})", s),
        Some(ValorRESP::Integer(i)) => format!("Integer({})", i),
        Some(ValorRESP::Array(arr)) => format!("Array(len={})", arr.len()),
        Some(ValorRESP::Null) => "Null".to_string(),
        Some(_) => "Otro".to_string(),
        None => "None".to_string(),
    }
}

fn serializar_tipo(tipo: &TipoMensaje) -> ValorRESP {
    ValorRESP::SimpleString(format!("{:?}", tipo))
}

fn serializar_flags(flags: &[String]) -> ValorRESP {
    ValorRESP::Array(
        flags
            .iter()
            .map(|f| ValorRESP::SimpleString(f.clone()))
            .collect(),
    )
}

fn serializar_gossip_section(seccion: &[NodoInfo]) -> ValorRESP {
    ValorRESP::Array(seccion.iter().map(serialize_nodo_info).collect())
}

fn serializar_extra_data(
    req: &Option<FailoverAuthRequest>,
    ack: &Option<FailoverAuthAck>,
) -> Option<ValorRESP> {
    if let Some(req) = req {
        Some(ValorRESP::SimpleString(format!(
            "authreq:{}->{}|current_epoch:{}|config_epoch:{}",
            req.replica_id, req.master_id, req.current_epoch, req.config_epoch
        )))
    } else {
        ack.as_ref().map(|ack| {
            ValorRESP::SimpleString(format!(
                "authack:{}->{}|current_epoch:{}",
                ack.votante_id, ack.replica_id, ack.current_epoch
            ))
        })
    }
}

fn serializar_slots(slots: &[(u16, u16)]) -> ValorRESP {
    ValorRESP::Array(
        slots
            .iter()
            .map(|(inicio, fin)| {
                ValorRESP::Array(vec![
                    ValorRESP::Integer(*inicio as i64),
                    ValorRESP::Integer(*fin as i64),
                ])
            })
            .collect(),
    )
}

pub fn serializar_gossip(msg: &GossipMessage) -> ValorRESP {
    let mut elementos = vec![
        serializar_tipo(&msg.tipo),
        ValorRESP::SimpleString(msg.id_emisor.clone()),
        ValorRESP::SimpleString(msg.ip.clone()),
        ValorRESP::Integer(msg.puerto as i64),
        ValorRESP::Integer(msg.puerto_gossip as i64),
        serializar_flags(&msg.flags),
        ValorRESP::Integer(msg.timestamp_ping as i64),
        ValorRESP::Integer(msg.timestamp_pong as i64),
        serializar_gossip_section(&msg.gossip_section),
    ];

    let extra_data = match serializar_extra_data(&msg.failover_auth_request, &msg.failover_auth_ack)
    {
        Some(data) => data,
        None => ValorRESP::Null,
    };
    elementos.push(extra_data);

    ValorRESP::Array(elementos)
}

fn serialize_nodo_info(nodo: &NodoInfo) -> ValorRESP {
    let rol_str = match &nodo.rol {
        RolNodo::Master => "master".to_string(),
        RolNodo::Replica(id_master) => format!("replica:{}", id_master),
    };

    let flags_resp = ValorRESP::Array(
        nodo.flags
            .iter()
            .map(|f| ValorRESP::SimpleString(f.clone()))
            .collect(),
    );

    ValorRESP::Array(vec![
        ValorRESP::SimpleString(nodo.id.clone()),
        ValorRESP::SimpleString(nodo.ip.clone()),
        ValorRESP::Integer(nodo.puerto as i64),
        ValorRESP::Integer(nodo.puerto_gossip as i64),
        ValorRESP::SimpleString(format!("{:?}", nodo.estado)),
        ValorRESP::Integer(nodo.ultimo_ping as i64),
        ValorRESP::Integer(nodo.ultimo_pong as i64),
        flags_resp,
        ValorRESP::SimpleString(rol_str),
        serializar_epoch_manager(&nodo.epoch_manager),
        serializar_slots(&nodo.slots),
    ])
}

fn serializar_epoch_manager(manager: &EpochManager) -> ValorRESP {
    ValorRESP::Array(vec![
        ValorRESP::Integer(manager.get_config_epoch() as i64),
        ValorRESP::Integer(manager.get_current_epoch() as i64),
        ValorRESP::Integer(manager.get_last_vote_epoch() as i64),
    ])
}

fn deserializar_authreq(extra_str: &str) -> Result<FailoverAuthRequest, String> {
    let partes: Vec<&str> = extra_str
        .strip_prefix("authreq:")
        .ok_or("authreq mal formado: falta prefix")?
        .split('|')
        .collect();

    let (ids, current_epoch_str, config_epoch_str) = match partes.as_slice() {
        [ids, current, config] => (ids, current, config),
        _ => return Err("authreq mal formado: se esperaban 3 partes".to_string()),
    };

    let id_partes: Vec<&str> = ids.split("->").collect();
    if id_partes.len() != 2 {
        return Err("authreq mal formado: ids incorrectos".to_string());
    }

    let replica_id = id_partes[0].to_string();
    let master_id = id_partes[1].to_string();
    let current_epoch = current_epoch_str
        .strip_prefix("current_epoch:")
        .ok_or("authreq mal formado: current_epoch")?
        .parse::<u64>()
        .map_err(|_| "current_epoch inválido")?;
    let config_epoch = config_epoch_str
        .strip_prefix("config_epoch:")
        .ok_or("authreq mal formado: config_epoch")?
        .parse::<u64>()
        .map_err(|_| "config_epoch inválido")?;

    Ok(FailoverAuthRequest {
        replica_id,
        master_id,
        current_epoch,
        config_epoch,
    })
}

fn deserializar_authack(extra_str: &str) -> Result<FailoverAuthAck, String> {
    let partes: Vec<&str> = extra_str
        .strip_prefix("authack:")
        .ok_or("authack mal formado: falta prefix")?
        .split('|')
        .collect();

    let (ids, current_epoch_str) = match partes.as_slice() {
        [ids, current] => (ids, current),
        _ => return Err("authack mal formado: se esperaban 2 partes".to_string()),
    };

    let id_partes: Vec<&str> = ids.split("->").collect();
    if id_partes.len() != 2 {
        return Err("authack mal formado: ids incorrectos".to_string());
    }

    let votante_id = id_partes[0].to_string();
    let replica_id = id_partes[1].to_string();
    let current_epoch = current_epoch_str
        .strip_prefix("current_epoch:")
        .ok_or("authack mal formado: current_epoch")?
        .parse::<u64>()
        .map_err(|_| "current_epoch inválido")?;

    Ok(FailoverAuthAck {
        votante_id,
        replica_id,
        current_epoch,
    })
}

fn deserializar_slots(valor: &ValorRESP) -> Result<Vec<(u16, u16)>, String> {
    match valor {
        ValorRESP::Array(rangos) => rangos
            .iter()
            .map(|slot_par| match slot_par {
                ValorRESP::Array(pair) if pair.len() == 2 => {
                    let inicio = extraer_entero(&pair[0])? as u16;
                    let fin = extraer_entero(&pair[1])? as u16;
                    Ok((inicio, fin))
                }
                _ => Err("Slot mal formado, se esperaba par de enteros".to_string()),
            })
            .collect(),
        _ => Err("Se esperaba array de slots".to_string()),
    }
}

fn deserializar_epoch_manager(valor: &ValorRESP) -> Result<EpochManager, String> {
    let campos = match valor {
        ValorRESP::Array(c) if c.len() == 3 => c,
        _ => return Err("EpochManager mal formado".to_string()),
    };

    let config_epoch = extraer_entero(&campos[0])? as u64;
    let current_epoch = extraer_entero(&campos[1])? as u64;
    let last_vote_epoch = extraer_entero(&campos[2])? as u64;

    Ok(EpochManager::new(
        config_epoch,
        current_epoch,
        last_vote_epoch,
    ))
}

pub fn deserializar_gossip(valor: &ValorRESP) -> Result<GossipMessage, String> {
    const IDX_TIPO: usize = 0;
    const IDX_ID: usize = 1;
    const IDX_IP: usize = 2;
    const IDX_PUERTO: usize = 3;
    const IDX_PUERTO_GOSSIP: usize = 4;
    const IDX_FLAGS: usize = 5;
    const IDX_TIMESTAMP_PING: usize = 6;
    const IDX_TIMESTAMP_PONG: usize = 7;
    const IDX_GOSSIP_SECTION: usize = 8;
    const IDX_EXTRA_DATA: usize = 9;

    let arr = match valor {
        ValorRESP::Array(v) if v.len() >= 9 => v,
        _ => return Err("Formato de GossipMessage inválido: se esperaba Array".to_string()),
    };

    let tipo =
        deserializar_tipo(&arr[IDX_TIPO])?.ok_or("Tipo de mensaje desconocido".to_string())?;

    let mut failover_auth_request = None;
    let mut failover_auth_ack = None;

    if arr.len() > IDX_EXTRA_DATA {
        if let ValorRESP::SimpleString(extra_str) = &arr[IDX_EXTRA_DATA] {
            if extra_str.starts_with("authreq:") {
                failover_auth_request = Some(deserializar_authreq(extra_str)?);
            } else if extra_str.starts_with("authack:") {
                failover_auth_ack = Some(deserializar_authack(extra_str)?);
            }
        }
    }

    Ok(GossipMessage {
        tipo,
        id_emisor: extraer_string(&arr[IDX_ID])?,
        ip: extraer_string(&arr[IDX_IP])?,
        puerto: extraer_entero(&arr[IDX_PUERTO])? as u16,
        puerto_gossip: extraer_entero(&arr[IDX_PUERTO_GOSSIP])? as u16,
        flags: extraer_array_de_strings(&arr[IDX_FLAGS])?,
        timestamp_ping: extraer_entero(&arr[IDX_TIMESTAMP_PING])? as u64,
        timestamp_pong: extraer_entero(&arr[IDX_TIMESTAMP_PONG])? as u64,
        gossip_section: deserializar_gossip_section(&arr[IDX_GOSSIP_SECTION])?,
        failover_auth_request,
        failover_auth_ack,
    })
}

fn deserializar_tipo(v: &ValorRESP) -> Result<Option<TipoMensaje>, String> {
    Ok(match extraer_string(v)?.to_lowercase().as_str() {
        "ping" => Some(TipoMensaje::Ping),
        "pong" => Some(TipoMensaje::Pong),
        "fail" => Some(TipoMensaje::Fail),
        "failoverauthrequest" => Some(TipoMensaje::FailoverAuthRequest),
        "failoverauthack" => Some(TipoMensaje::FailoverAuthAck),
        _ => None,
    })
}

fn deserializar_gossip_section(v: &ValorRESP) -> Result<Vec<NodoInfo>, String> {
    if let ValorRESP::Array(nodos) = v {
        nodos.iter().map(deserializar_nodo_info).collect()
    } else {
        Err("Se esperaba Array para gossip_section".to_string())
    }
}

fn deserializar_nodo_info(v: &ValorRESP) -> Result<NodoInfo, String> {
    const IDX_ID: usize = 0;
    const IDX_IP: usize = 1;
    const IDX_PUERTO: usize = 2;
    const IDX_PUERTO_GOSSIP: usize = 3;
    const IDX_ESTADO: usize = 4;
    const IDX_ULTIMO_PING: usize = 5;
    const IDX_ULTIMO_PONG: usize = 6;
    const IDX_FLAGS: usize = 7;
    const IDX_ROL: usize = 8;
    const IDX_EPOCH_MANAGER: usize = 9;
    const IDX_SLOTS: usize = 10;
    const TOTAL_CAMPOS: usize = 11;

    let campos = match v {
        ValorRESP::Array(c) if c.len() == TOTAL_CAMPOS => c,
        _ => return Err("NodoInfo mal formado".to_string()),
    };

    let rol_str = extraer_string(&campos[IDX_ROL])?;
    let rol = if rol_str == "master" {
        RolNodo::Master
    } else if rol_str.starts_with("replica:") {
        let id_master = rol_str
            .strip_prefix("replica:")
            .ok_or("Replica sin ID master")?
            .to_string();
        RolNodo::Replica(id_master)
    } else {
        return Err("Rol desconocido".to_string());
    };

    let slots = deserializar_slots(&campos[IDX_SLOTS])?;
    let epoch_manager = deserializar_epoch_manager(&campos[IDX_EPOCH_MANAGER])?;

    Ok(NodoInfo {
        id: extraer_string(&campos[IDX_ID])?,
        ip: extraer_string(&campos[IDX_IP])?,
        puerto: extraer_entero(&campos[IDX_PUERTO])? as u16,
        puerto_gossip: extraer_entero(&campos[IDX_PUERTO_GOSSIP])? as u16,
        estado: match extraer_string(&campos[IDX_ESTADO])?.as_str() {
            "Ok" => EstadoNodo::Ok,
            "PFail" => EstadoNodo::PFail,
            "Fail" => EstadoNodo::Fail,
            _ => return Err("Estado de nodo inválido".to_string()),
        },
        ultimo_ping: extraer_entero(&campos[IDX_ULTIMO_PING])? as u64,
        ultimo_pong: extraer_entero(&campos[IDX_ULTIMO_PONG])? as u64,
        flags: extraer_array_de_strings(&campos[IDX_FLAGS])?,
        rol,
        epoch_manager,
        slots,
    })
}

fn extraer_string(v: &ValorRESP) -> Result<String, String> {
    match v {
        ValorRESP::SimpleString(s) => Ok(s.clone()),
        _ => Err("Se esperaba SimpleString".to_string()),
    }
}

fn extraer_entero(v: &ValorRESP) -> Result<i64, String> {
    match v {
        ValorRESP::Integer(n) => Ok(*n),
        _ => Err("Se esperaba Integer".to_string()),
    }
}

fn extraer_array_de_strings(v: &ValorRESP) -> Result<Vec<String>, String> {
    match v {
        ValorRESP::Array(arr) => arr.iter().map(extraer_string).collect(),
        _ => Err("Se esperaba Array de SimpleString".to_string()),
    }
}
