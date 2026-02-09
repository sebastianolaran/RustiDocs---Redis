use std::sync::{Arc, Mutex};

/// Estructura para manejar los epochs de un nodo.
/// Se utiliza para coordinar elecciones de failover.
#[derive(Default, Debug, Clone, Copy)]
pub struct EpochManager {
    current_epoch: u64,
    config_epoch: u64,
    last_vote_epoch: u64,
}

impl EpochManager {
    pub fn new(config: u64, current: u64, vote: u64) -> Self {
        Self {
            current_epoch: current,
            config_epoch: config,
            last_vote_epoch: vote,
        }
    }

    // Modificadores

    /// Incrementa el current_epoch y lo retorna.
    pub fn incrementar_current_epoch_y_obtener(&mut self) -> u64 {
        self.current_epoch += 1;
        self.current_epoch
    }

    /// Actualiza el current_epoch solo si el nuevo valor es mayor.
    pub fn actualizar_current_epoch_si_mayor(&mut self, nuevo_epoch: u64) {
        if nuevo_epoch > self.current_epoch {
            self.current_epoch = nuevo_epoch;
        }
    }

    /// Actualiza el config_epoch solo si el nuevo valor es mayor.
    pub fn actualizar_config_epoch_si_mayor(&mut self, nuevo: u64) {
        if nuevo >= self.config_epoch {
            self.config_epoch = nuevo;
        } else {
            println!("[WARNING] se intento actualizar config_epoch a un valor menor")
        }
    }

    /// Establece un nuevo config_epoch y sincroniza last_vote_epoch con current_epoch.
    /// Usado al ser promovido a master.
    pub fn establecer_config_epoch_y_sync_vote(&mut self, nuevo_config_epoch: u64) {
        self.config_epoch = nuevo_config_epoch;
        self.last_vote_epoch = self.current_epoch;
    }

    /// Actualiza el last_vote_epoch.
    /// Usado cuando se emite un voto para una solicitud de failover.
    pub fn actualizar_last_vote_epoch(&mut self, epoch: u64) {
        self.last_vote_epoch = epoch;
    }

    // Verificadores

    /// Retorna true si el nuevo epoch es mayor al current_epoch.
    pub fn debe_actualizar_current_epoch(&self, nuevo: u64) -> bool {
        nuevo > self.current_epoch
    }

    /// Retorna true si el nuevo config_epoch es mayor al actual.
    pub fn debe_actualizar_config_epoch(&self, nuevo: u64) -> bool {
        nuevo > self.config_epoch
    }

    /// Determina si se debería votar por un candidato con el epoch dado.
    pub fn debe_votar_por(&self, requested_epoch: u64) -> bool {
        requested_epoch > self.last_vote_epoch && requested_epoch >= self.current_epoch
    }

    // Getters simples

    pub fn get_current_epoch(&self) -> u64 {
        self.current_epoch
    }

    pub fn get_config_epoch(&self) -> u64 {
        self.config_epoch
    }

    pub fn get_last_vote_epoch(&self) -> u64 {
        self.last_vote_epoch
    }
}

pub type SharedEpochManager = Arc<Mutex<EpochManager>>;
