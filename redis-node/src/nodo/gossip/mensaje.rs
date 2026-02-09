use crate::nodo::replica_promotion::epoch::EpochManager;
use std::fmt;

use super::utils::timestamp_actual;

#[derive(Clone, Debug, PartialEq)]
pub enum EstadoNodo {
    Ok,
    PFail,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RolNodo {
    Master,
    Replica(String), // id del master
}

#[derive(Clone, Debug)]
pub struct NodoInfo {
    pub id: String,
    pub ip: String,
    pub puerto: u16,
    pub puerto_gossip: u16,
    pub estado: EstadoNodo,
    pub ultimo_ping: u64,
    pub ultimo_pong: u64,
    pub flags: Vec<String>,
    pub rol: RolNodo,
    pub epoch_manager: EpochManager,
    pub slots: Vec<(u16, u16)>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum TipoMensaje {
    Ping,
    Pong,
    Fail,
    FailoverAuthRequest,
    FailoverAuthAck,
}

#[derive(Debug, Clone)]
pub struct GossipMessage {
    pub tipo: TipoMensaje,
    pub id_emisor: String,
    pub ip: String,
    pub puerto: u16,
    pub puerto_gossip: u16,
    pub flags: Vec<String>,
    pub timestamp_ping: u64,
    pub timestamp_pong: u64,
    pub gossip_section: Vec<NodoInfo>,
    pub failover_auth_request: Option<FailoverAuthRequest>,
    pub failover_auth_ack: Option<FailoverAuthAck>,
}

#[derive(Debug, Clone)]
pub struct FailoverAuthRequest {
    pub replica_id: String,
    pub master_id: String,
    pub current_epoch: u64,
    pub config_epoch: u64,
}

#[derive(Debug, Clone)]
pub struct FailoverAuthAck {
    pub votante_id: String,
    pub replica_id: String,
    pub current_epoch: u64,
}

impl NodoInfo {
    pub fn new(
        id: String,
        ip: String,
        puerto: u16,
        puerto_gossip: u16,
        rol: RolNodo,
        slots: Vec<(u16, u16)>,
    ) -> Self {
        let flags = match &rol {
            RolNodo::Master => vec!["master".to_string()],
            RolNodo::Replica(_) => vec!["replica".to_string()],
        };

        NodoInfo {
            id,
            ip,
            puerto,
            puerto_gossip,
            estado: EstadoNodo::Ok,
            ultimo_ping: 0,
            ultimo_pong: 0,
            flags,
            rol,
            epoch_manager: EpochManager::new(0, 0, 0),
            slots,
        }
    }

    pub fn es_master(&self) -> bool {
        matches!(self.rol, RolNodo::Master)
    }

    pub fn es_replica(&self) -> bool {
        matches!(self.rol, RolNodo::Replica(_))
    }

    pub fn id_master(&self) -> Option<&String> {
        match &self.rol {
            RolNodo::Replica(id) => Some(id),
            _ => None,
        }
    }

    pub fn get_id(&self) -> &String {
        &self.id
    }
    pub fn get_ip(&self) -> &String {
        &self.ip
    }

    pub fn promover_a_master(&mut self, nuevo_config_epoch: u64) {
        self.rol = RolNodo::Master;
        self.flags = vec!["master".to_string()];

        self.epoch_manager
            .establecer_config_epoch_y_sync_vote(nuevo_config_epoch);

        println!(
            "[REPLICA PROMOTION] Nodo {} promovido a MASTER con config_epoch = {}",
            self.id, nuevo_config_epoch
        );
    }
}

impl Default for NodoInfo {
    fn default() -> Self {
        NodoInfo::new(
            "".to_string(),
            "127.0.0.1".to_string(),
            0,
            0,
            RolNodo::Replica("desconocido".to_string()),
            vec![(0, 16383)],
        )
    }
}

impl GossipMessage {
    pub fn nuevo_pong_con_gossip(emisor: &NodoInfo, gossip_section: Vec<NodoInfo>) -> Self {
        GossipMessage {
            tipo: TipoMensaje::Pong,
            id_emisor: emisor.id.clone(),
            ip: emisor.ip.clone(),
            puerto: emisor.puerto,
            puerto_gossip: emisor.puerto_gossip,
            flags: emisor.flags.clone(),
            timestamp_ping: emisor.ultimo_ping,
            timestamp_pong: timestamp_actual(),
            gossip_section,
            failover_auth_request: None,
            failover_auth_ack: None,
        }
    }
}

impl fmt::Display for RolNodo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RolNodo::Master => write!(f, "Master"),
            RolNodo::Replica(id) => write!(f, "Replica({})", id),
        }
    }
}
