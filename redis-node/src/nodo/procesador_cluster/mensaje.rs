use crate::nodo::gossip::mensaje::GossipMessage;

#[derive(Debug, Clone)]
pub enum MensajeCluster {
    Gossip(GossipMessage),

    FailoverAuthRequest {
        id_replica: String,
        master_id: String,
        current_epoch: u64,
        config_epoch_master: u64,
    },

    FailoverAuthAck {
        id_master: String,
        id_replica: String,
        epoch_voto: u64,
        timestamp_ping_master: u64,
    },

    PubSub {
        tipo: TipoPubSub,
        canal: String,
        payload: Option<String>,
        origen: String,
    },

    ReplicacionDB {
        operacion: OperacionDB,
        clave: Option<String>,
        valor: Option<String>,
        ttl: Option<u64>,
    },
}

#[derive(Debug, Clone)]
pub enum TipoPubSub {
    Publish,
    Subscribe,
    Unsubscribe,
}

#[derive(Debug, Clone)]
pub enum OperacionDB {
    Set,
    Del,
    FlushAll,
    Expire,
}
