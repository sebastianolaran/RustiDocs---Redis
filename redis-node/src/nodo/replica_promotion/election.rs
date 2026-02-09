use std::collections::HashSet;
use std::sync::Mutex;

use crate::nodo::gossip::mensaje::{FailoverAuthAck, NodoInfo};

use crate::Logger;

/// Maneja el proceso de elección de un nuevo master desde una réplica.
pub struct ClusterSim {
    pub epoch_actual: u64,
    pub votos_recibidos: Mutex<HashSet<String>>,
    pub total_masters_vivos: usize,
    pub node_timeout_ms: u64,
}

impl ClusterSim {
    pub fn new(epoch_actual: u64, total_masters_vivos: usize, node_timeout_ms: u64) -> Self {
        Self {
            epoch_actual,
            votos_recibidos: Mutex::new(HashSet::new()),
            total_masters_vivos,
            node_timeout_ms,
        }
    }

    /// Agrega un voto recibido si pertenece al epoch actual. Retorna true si es un voto válido y nuevo.
    pub fn recibir_voto(&self, ack: FailoverAuthAck) -> bool {
        if ack.current_epoch != self.epoch_actual {
            return false;
        }

        match self.votos_recibidos.lock() {
            Ok(mut votos) => votos.insert(ack.votante_id),
            Err(e) => {
                eprintln!(
                    "[REPLICA PROMOTION] Error al bloquear votos_recibidos: {}",
                    e
                );
                false
            }
        }
    }

    /// Devuelve la cantidad de votos únicos acumulados.
    pub fn contar_votos(&self) -> usize {
        match self.votos_recibidos.lock() {
            Ok(votos) => votos.len(),
            Err(e) => {
                eprintln!(
                    "[REPLICA PROMOTION] Error al bloquear votos_recibidos en contar_votos: {}",
                    e
                );
                0
            }
        }
    }

    /// Verifica si se alcanzó el quorum y se debe promover a master.
    pub fn verificar_y_promoverse_si_corresponde(
        &self,
        self_info: &mut NodoInfo,
        logger: &Logger,
    ) -> bool {
        let votos = self.contar_votos();
        let mayoria = (self.total_masters_vivos / 2) + 1;

        if votos >= mayoria {
            let nuevo_config_epoch = self_info
                .epoch_manager
                .incrementar_current_epoch_y_obtener();
            self_info.promover_a_master(nuevo_config_epoch);

            logger.log_event(format!(
                "[REPLICA PROMOTION] Nodo {} se promovió a MASTER con epoch {} (votos: {}, mayoría requerida: {})",
                self_info.id, nuevo_config_epoch, votos, mayoria
            ));
            true
        } else {
            logger.log_event(format!(
                "[REPLICA PROMOTION] Nodo {} no alcanzó mayoría (votos: {}, mayoría requerida: {})",
                self_info.id, votos, mayoria
            ));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voto_rechazado_por_epoch_distinto() {
        let sim = ClusterSim::new(5, 3, 1000);
        let resultado = sim.recibir_voto(FailoverAuthAck {
            current_epoch: 3,
            votante_id: "v1".to_string(),
            replica_id: "r1".to_string(),
        });
        assert!(!resultado);
    }
}
