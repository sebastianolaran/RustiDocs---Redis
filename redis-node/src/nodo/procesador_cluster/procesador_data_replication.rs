use crate::nodo::Nodo;
use shared::{
    protocolo_resp::{ConstructorRESP, ValorRESP},
    utils::is_escritura,
};

pub fn procesar_mensaje_data_replication(valor: ValorRESP, nodo: &mut Nodo) -> Option<ValorRESP> {
    if let ValorRESP::Array(items) = valor {
        if items.len() < 2 {
            return Some(ConstructorRESP::error(
                "Comando DATA_REPLICATION incompleto",
            ));
        }

        let valor_resp_persistencia: &ValorRESP = &items[1];

        let array_resp_persistencia = match valor_resp_persistencia {
            ValorRESP::Array(valores) => valores,
            _ => return Some(ConstructorRESP::error("Comando DATA_REPLICATION inválido")),
        };

        let comando_persistencia = match &array_resp_persistencia[0] {
            ValorRESP::BulkString(s) => s.to_string(),
            _ => return Some(ConstructorRESP::error("Comando de persistencia inválido")),
        };

        if !is_escritura(&comando_persistencia) {
            return Some(ConstructorRESP::error(&format!(
                "El comando {comando_persistencia} no es de escritura"
            )));
        }

        nodo.logger.log_event(format!(
            "[DATA_REPLICATION] Recibido comando {comando_persistencia} inter-nodo"
        ));

        nodo.procesar_mensaje_data_replication(valor_resp_persistencia);
        None
    } else {
        Some(ConstructorRESP::error("Mensaje DATA_REPLICATION inválido"))
    }
}
