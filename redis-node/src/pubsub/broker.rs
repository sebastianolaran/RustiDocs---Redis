use std::{
    collections::{HashMap, HashSet},
    io::{Read, Write},
    sync::{Arc, Mutex},
};

use shared::aes::CryptoCtx;

pub trait ReadWrite: Read + Write + Send + Sync {}

impl<RW> ReadWrite for RW where RW: Read + Write + Send + Sync {}

#[derive(Default)]
pub struct PubSubBroker {
    suscriptores: HashMap<String, Arc<Mutex<dyn ReadWrite>>>,
    canales: HashMap<String, HashSet<String>>,
}

impl PubSubBroker {
    pub fn new() -> Self {
        Self {
            suscriptores: HashMap::new(),
            canales: HashMap::new(),
        }
    }

    pub fn agregar_suscriptor(
        &mut self,
        id: &str,
        stream: Arc<Mutex<dyn ReadWrite>>,
        canales: &[String],
    ) -> Vec<(String, usize)> {
        self.suscriptores
            .entry(id.to_string())
            .or_insert_with(|| stream);

        let mut respuestas: Vec<(String, usize)> = Vec::new();

        if canales.is_empty() {
            return respuestas;
        }

        for canal in canales {
            let suscriptores_canal = self.canales.entry(canal.clone()).or_default();

            if !suscriptores_canal.insert(id.to_string()) {
                continue;
            }

            let total_suscripciones_cliente: usize = self.contar_suscripciones(id);

            respuestas.push((canal.to_string(), total_suscripciones_cliente));
        }

        respuestas
    }

    pub fn remover_suscriptor(&mut self, id: &str, canales: &[String]) -> Vec<(String, usize)> {
        if canales.is_empty() {
            return self.remover_todas_las_suscripciones(id);
        }

        let mut resultados = Vec::new();

        for canal in canales {
            let fue_removido = self
                .canales
                .get_mut(canal)
                .is_some_and(|suscriptores_canal| suscriptores_canal.remove(id));

            if fue_removido {
                let total_suscripciones_cliente: usize = self.contar_suscripciones(id);

                resultados.push((canal.clone(), total_suscripciones_cliente));

                if total_suscripciones_cliente == 0 {
                    self.suscriptores.remove(id);
                }
            }
        }

        resultados
    }

    pub fn remover_todas_las_suscripciones(&mut self, id: &str) -> Vec<(String, usize)> {
        let mut resultados: Vec<(String, usize)> = Vec::new();

        let canales_suscriptos: Vec<String> = self
            .canales
            .iter()
            .filter_map(|(canal, suscriptores)| {
                if suscriptores.contains(id) {
                    Some(canal.clone())
                } else {
                    None
                }
            })
            .collect();

        for canal in canales_suscriptos {
            if let Some(suscriptores) = self.canales.get_mut(&canal) {
                suscriptores.remove(id);
            }

            let total_suscripciones_cliente: usize = self.contar_suscripciones(id);

            resultados.push((canal, total_suscripciones_cliente));
        }
        self.suscriptores.remove(id);

        resultados
    }

    pub fn contar_suscripciones(&self, id: &str) -> usize {
        self.canales
            .values()
            .filter(|suscriptores| suscriptores.contains(id))
            .count()
    }

    pub fn crear_canal(&mut self, nombre_canal: String) {
        self.canales.entry(nombre_canal).or_default();
    }

    pub fn publicar_mensaje(
        &mut self,
        nombre_canal: &str,
        mensaje: &str,
        crypto: Arc<CryptoCtx>,
    ) -> i64 {
        let mut cantidad_receptores: i64 = 0;

        if let Some(canal) = self.canales.get(nombre_canal) {
            for id_suscriptor in canal {
                let suscriptor = match self.suscriptores.get(id_suscriptor) {
                    Some(s) => s,
                    None => continue,
                };

                let mut stream = match suscriptor.lock() {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                let datos_encriptados = crypto.encrypt_and_prefix_len(mensaje.as_bytes());

                if stream.write_all(&datos_encriptados).is_ok() {
                    cantidad_receptores += 1;
                }
            }
        }

        cantidad_receptores
    }
}

#[cfg(test)]
mod tests {
    use shared::aes::{CRYPTO_KEY, PREFIX_LEN_BYTES};

    use super::*;
    use std::io::Cursor;

    #[test]
    fn crea_un_canal() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        assert!(broker.canales.contains_key("canal1"));
    }

    #[test]
    fn agrega_suscriptor_a_un_canal() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();

        let respuestas: Vec<(String, usize)> =
            broker.agregar_suscriptor(&id, stream, &["canal1".to_string()]);

        let suscriptor: Option<&Arc<Mutex<dyn ReadWrite>>> = broker.suscriptores.get("cliente1");
        let ids_suscriptores: &HashSet<String> = broker.canales.get("canal1").unwrap();

        assert!(ids_suscriptores.contains("cliente1"));
        assert!(suscriptor.is_some());
        assert_eq!(respuestas, vec![("canal1".to_string(), 1)]);
    }

    #[test]
    fn agrega_suscriptor_a_multiples_canales() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();

        let respuestas: Vec<(String, usize)> =
            broker.agregar_suscriptor(&id, stream, &["canal1".to_string(), "canal2".to_string()]);

        let suscriptor: Option<&Arc<Mutex<dyn ReadWrite>>> = broker.suscriptores.get("cliente1");
        let ids_suscriptores_canal1: &HashSet<String> = broker.canales.get("canal1").unwrap();
        let ids_suscriptores_canal2: &HashSet<String> = broker.canales.get("canal2").unwrap();

        assert!(ids_suscriptores_canal1.contains("cliente1"));
        assert!(ids_suscriptores_canal2.contains("cliente1"));
        assert!(suscriptor.is_some());
        assert_eq!(
            respuestas,
            vec![("canal1".to_string(), 1), ("canal2".to_string(), 2)]
        );
    }

    #[test]
    fn agrega_suscriptor_a_un_canal_no_existente() {
        let mut broker: PubSubBroker = PubSubBroker::new();

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();

        let respuestas: Vec<(String, usize)> =
            broker.agregar_suscriptor(&id, stream, &["canal1".to_string()]);

        let ids_suscriptores: &HashSet<String> = broker.canales.get("canal1").unwrap();
        let suscriptor: Option<&Arc<Mutex<dyn ReadWrite>>> = broker.suscriptores.get("cliente1");

        assert!(ids_suscriptores.contains("cliente1"));
        assert!(suscriptor.is_some());
        assert_eq!(respuestas, vec![("canal1".to_string(), 1)]);
    }

    #[test]
    fn agrega_suscriptor_a_un_canal_ya_suscripto() {
        let mut broker: PubSubBroker = PubSubBroker::new();

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();

        broker.agregar_suscriptor(&id, stream.clone(), &["canal1".to_string()]);

        let respuestas = broker.agregar_suscriptor(&id, stream, &["canal1".to_string()]);

        let ids_suscriptores: &HashSet<String> = broker.canales.get("canal1").unwrap();
        let suscriptor: Option<&Arc<Mutex<dyn ReadWrite>>> = broker.suscriptores.get("cliente1");

        assert!(ids_suscriptores.contains("cliente1"));
        assert!(suscriptor.is_some());
        assert!(respuestas.is_empty());
    }

    #[test]
    fn publica_mensaje() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        let crypto_ctx = Arc::new(CryptoCtx::new(*CRYPTO_KEY));

        broker.crear_canal("canal1".to_string());

        // Suscriptor 1
        let stream1: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id1: String = "cliente1".to_string();
        broker.agregar_suscriptor(&id1, stream1.clone(), &["canal1".to_string()]);

        // Suscriptor 2
        let stream2: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id2: String = "cliente2".to_string();
        broker.agregar_suscriptor(&id2, stream2.clone(), &["canal1".to_string()]);

        let mensaje: &str = "mensaje";
        let cantidad_receptores = broker.publicar_mensaje("canal1", mensaje, crypto_ctx.clone());

        let descifrar_y_convertir = |stream: &Arc<Mutex<Cursor<Vec<u8>>>>| -> String {
            let guard = stream.lock().unwrap();
            let bytes = guard.get_ref();

            let len_bytes = &bytes[..PREFIX_LEN_BYTES];
            let msg_len = u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;

            let encrypted_msg = &bytes[PREFIX_LEN_BYTES..PREFIX_LEN_BYTES + msg_len];

            let decrypted_bytes = crypto_ctx.decrypt(encrypted_msg).unwrap();
            String::from_utf8(decrypted_bytes).unwrap()
        };

        let mensaje_recibido1 = descifrar_y_convertir(&stream1.clone());
        let mensaje_recibido2 = descifrar_y_convertir(&stream2.clone());

        assert_eq!(mensaje_recibido1, mensaje);
        assert_eq!(mensaje_recibido2, mensaje);
        assert_eq!(cantidad_receptores, 2);
    }

    #[test]
    fn suscriptor_desuscribe_de_canal() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();
        broker.agregar_suscriptor(&id, stream, &["canal1".to_string()]);

        let respuestas: Vec<(String, usize)> =
            broker.remover_suscriptor(&id, &["canal1".to_string()]);

        assert_eq!(respuestas, vec![("canal1".to_string(), 0)]);
    }

    #[test]
    fn suscriptor_desuscribe_de_multiples_canales() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();
        broker.agregar_suscriptor(&id, stream, &["canal1".to_string(), "canal2".to_string()]);

        let respuestas: Vec<(String, usize)> =
            broker.remover_suscriptor(&id, &["canal1".to_string(), "canal2".to_string()]);

        assert_eq!(
            respuestas,
            vec![("canal1".to_string(), 1), ("canal2".to_string(), 0)]
        );
    }

    #[test]
    fn suscriptor_desuscribe_de_todos_los_canales() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id: String = "cliente1".to_string();
        broker.agregar_suscriptor(
            &id,
            stream,
            &[
                "canal1".to_string(),
                "canal2".to_string(),
                "canal3".to_string(),
            ],
        );

        let respuestas: Vec<(String, usize)> = broker.remover_suscriptor(&id, &[]);

        assert_eq!(respuestas.len(), 3);
    }

    #[test]
    fn suscriptor_desuscribe_de_canal_no_suscripto() {
        let mut broker: PubSubBroker = PubSubBroker::new();
        broker.crear_canal("canal1".to_string());

        let id: String = "cliente1".to_string();

        let respuestas: Vec<(String, usize)> =
            broker.remover_suscriptor(&id, &["canal1".to_string()]);

        assert!(respuestas.is_empty());
    }
}
