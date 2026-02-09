use crate::nodo::Nodo;
use shared::protocolo_resp::{ConstructorRESP, ValorRESP};

pub fn procesar_mensaje_pubsub(valor: ValorRESP, nodo: &mut Nodo) -> Option<ValorRESP> {
    if let ValorRESP::Array(items) = valor {
        if items.len() < 2 {
            return Some(ConstructorRESP::error("Comando PUBSUB incompleto"));
        }

        let comando_resp_pubsub = match &items[1] {
            ValorRESP::Array(valores_pubsub) => valores_pubsub,
            _ => return Some(ConstructorRESP::error("Comando PUBSUB inválido")),
        };

        if let ValorRESP::BulkString(comando) = &comando_resp_pubsub[0] {
            if comando != "PUBLISH" {
                return Some(ConstructorRESP::error("Comando PUBSUB no reconocido"));
            }

            if comando_resp_pubsub.len() < 3 {
                return Some(ConstructorRESP::error("Faltan argumentos para PUBLISH"));
            }

            let canal = match &comando_resp_pubsub[1] {
                ValorRESP::BulkString(s) => s.clone(),
                _ => return Some(ConstructorRESP::error("Canal inválido")),
            };
            let mensaje = match &comando_resp_pubsub[2] {
                ValorRESP::BulkString(s) => s.clone(),
                _ => return Some(ConstructorRESP::error("Mensaje inválido")),
            };

            let mensaje_formateado = ValorRESP::Array(vec![
                ValorRESP::BulkString("message".to_string()),
                ValorRESP::BulkString(canal.clone()),
                ValorRESP::BulkString(mensaje.clone()),
            ]);

            nodo.logger.log_event(format!(
                "[PUBSUB] Recibido PUBLISH inter-nodo en canal {canal}: {mensaje}"
            ));

            let mensaje_serializado = ConstructorRESP::valor_resp_a_string(&mensaje_formateado);
            nodo.pubsub_broker.publicar_mensaje(
                &canal,
                &mensaje_serializado,
                nodo.crypto_ctx.clone(),
            );
            None
        } else {
            Some(ConstructorRESP::error("Mensaje PUBSUB inválido"))
        }
    } else {
        Some(ConstructorRESP::error("Mensaje PUBSUB inválido"))
    }
}
