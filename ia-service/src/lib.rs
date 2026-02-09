use cliente_ia::ClienteIA;
use shared::{
    aes::{CRYPTO_KEY, CryptoCtx, PREFIX_LEN_BYTES},
    cluster_map::{ClusterMap, RUTA_CONFIG_CLUSTER},
    eventos::{RespuestaGeneracionIA, SolicitarGeneracionIA, obtener_tipo_evento},
    protocolo_resp::{ConstructorRESP, ValorRESP},
    threadpool::ThreadPool,
};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

type Conexion = Arc<Mutex<Option<Arc<Mutex<TcpStream>>>>>;
type ClusterHandle = Arc<Mutex<ClusterMap>>;

pub struct Contexto {
    pub conexion: Conexion,
    pub cliente_ia: Arc<ClienteIA>,
    pub cluster_map: ClusterHandle,
    pub thread_pool: Arc<ThreadPool>,
    pub suscrito_a_ia: Arc<Mutex<bool>>,
    pub crypto: Arc<CryptoCtx>,
}

pub struct ServicioIa {
    conexion: Conexion,
    cluster_map: ClusterHandle,
    cliente_ia: Arc<ClienteIA>,
    thread_pool: Arc<ThreadPool>,
    suscrito_a_ia: Arc<Mutex<bool>>,
    crypto_ctx: Arc<CryptoCtx>,
}

impl ServicioIa {
    pub fn new(cliente_ia: Arc<ClienteIA>) -> Self {
        let mut cluster_map: ClusterMap = ClusterMap::new("none".to_string());
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG_CLUSTER);

        let num_threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get().min(4)); 

        let thread_pool = match ThreadPool::new(num_threads) {
            Ok(pool) => Arc::new(pool),
            Err(e) => {
                eprintln!("Error creando threadpool: {}", e);
                std::process::exit(1);
            }
        };

        ServicioIa {
            conexion: Arc::new(Mutex::new(None)),
            cluster_map: Arc::new(Mutex::new(cluster_map)),
            cliente_ia,
            thread_pool,
            suscrito_a_ia: Arc::new(Mutex::new(false)),
            crypto_ctx: Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        }
    }

    pub fn iniciar(&self) {
        let (emisor_mensajes_nodo, receptor_mensajes_nodo) = channel::<ValorRESP>();
        let conexion_clone = Arc::clone(&self.conexion);
        let crypto = Arc::clone(&self.crypto_ctx);

        thread::spawn(move || {
            ServicioIa::manejar_envio_mensaje_nodo(receptor_mensajes_nodo, conexion_clone, crypto);
        });

        loop {
            self.checkear_conexion_nodo(&emisor_mensajes_nodo);
            self.asegurar_suscripcion_ia(&emisor_mensajes_nodo);
            thread::sleep(Duration::from_secs(5));
        }
    }

    fn checkear_conexion_nodo(&self, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        if matches!(self.conexion.lock(), Ok(guard) if guard.is_some()) {
            return;
        }

        let nodo = match self.cluster_map.lock() {
            Ok(cluster) => match cluster.obtener_nodo_aleatorio_del_cluster() {
                Some(n) => n,
                None => {
                    println!("No hay nodos disponibles en el cluster");
                    return;
                }
            },
            Err(e) => {
                eprintln!("No se pudo obtener el lock del cluster_map: {}", e);
                return;
            }
        };

        match TcpStream::connect(&nodo) {
            Ok(stream_read) => {
                println!("✅ Conectado a {}", nodo);
                let stream_write = stream_read.try_clone().unwrap();
                let stream_arc = Arc::new(Mutex::new(stream_write));
                let crypto = Arc::clone(&self.crypto_ctx);

                match self.conexion.lock() {
                    Ok(mut conexion_guard) => {
                        *conexion_guard = Some(Arc::clone(&stream_arc));
                    }
                    Err(poisoned) => {
                        *poisoned.into_inner() = Some(Arc::clone(&stream_arc));
                    }
                }

                Self::suscribirse_a_canal_ia(emisor_mensajes_nodo);
                match self.suscrito_a_ia.lock() {
                    Ok(mut suscrito_guard) => {
                        *suscrito_guard = true;
                    }
                    Err(poisoned) => {
                        *poisoned.into_inner() = true;
                    }
                }

                let contexto = Contexto {
                    conexion: Arc::clone(&self.conexion),
                    cliente_ia: Arc::clone(&self.cliente_ia),
                    cluster_map: Arc::clone(&self.cluster_map),
                    thread_pool: Arc::clone(&self.thread_pool),
                    suscrito_a_ia: Arc::clone(&self.suscrito_a_ia),
                    crypto,
                };

                let em = emisor_mensajes_nodo.clone();
                let nodo_clonado = nodo.to_string();
                thread::spawn(move || {
                    ServicioIa::manejar_conexion_nodo(&nodo_clonado, stream_read, em, contexto);
                });
            }
            Err(e) => {
                println!("❌ Falló conexión a {}: {}", nodo, e);
            }
        }
    }

    fn asegurar_suscripcion_ia(&self, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        let conexion_valida = match self.conexion.lock() {
            Ok(conexion_guard) => conexion_guard.is_some(),
            Err(poisoned) => poisoned.into_inner().is_some(),
        };

        let no_suscripto = match self.suscrito_a_ia.lock() {
            Ok(suscripto_guard) => !*suscripto_guard,
            Err(poisoned) => !*poisoned.into_inner(),
        };

        if conexion_valida && no_suscripto {
            Self::suscribirse_a_canal_ia(emisor_mensajes_nodo);
            match self.suscrito_a_ia.lock() {
                Ok(mut suscripto_guard) => *suscripto_guard = true,
                Err(poisoned) => *poisoned.into_inner() = true,
            }
        }
    }

    fn manejar_conexion_nodo(
        nodo: &String,
        mut stream_read: TcpStream,
        emisor_mensajes_nodo: Sender<ValorRESP>,
        contexto: Contexto,
    ) {
        let mut acumulador_cifrado = Vec::new();
        let mut buffer = [0; 1024];
        let mut acumulador_mensaje_resp = String::new();

        loop {
            match stream_read.read(&mut buffer) {
                Ok(bytes_leidos) => {
                    if bytes_leidos > 0 {
                        acumulador_cifrado.extend_from_slice(&buffer[..bytes_leidos]);

                        while acumulador_cifrado.len() >= PREFIX_LEN_BYTES {
                            let len_bytes = &acumulador_cifrado[..PREFIX_LEN_BYTES];
                            let msg_len =
                                u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;

                            if acumulador_cifrado.len() < PREFIX_LEN_BYTES + msg_len {
                                break;
                            }

                            let encrypted_msg = acumulador_cifrado
                                [PREFIX_LEN_BYTES..PREFIX_LEN_BYTES + msg_len]
                                .to_vec();

                            match contexto.crypto.decrypt(&encrypted_msg) {
                                Ok(decrypted_bytes) => {
                                    if let Ok(cadena_resp) = std::str::from_utf8(&decrypted_bytes) {
                                        acumulador_mensaje_resp.push_str(cadena_resp);

                                        while let Ok((valor, consumidos)) =
                                            ConstructorRESP::parsear_fragmentado(
                                                &acumulador_mensaje_resp,
                                            )
                                        {
                                            acumulador_mensaje_resp.drain(..consumidos);

                                            if let ValorRESP::Array(items) = valor {
                                                Self::manejar_tipo_de_respuesta(
                                                    &items,
                                                    &contexto,
                                                    &emisor_mensajes_nodo,
                                                );
                                            } else {
                                                println!(
                                                    "Descartando otro tipo de respuesta resp {:?}",
                                                    valor
                                                );
                                            }
                                        }
                                    } else {
                                        println!("❌ Error UTF-8 al interpretar datos del cliente");
                                    }
                                }
                                Err(e) => {
                                    println!("❌ Error al desencriptar mensaje: {}", e);
                                    break;
                                }
                            }
                            acumulador_cifrado.drain(..PREFIX_LEN_BYTES + msg_len);
                        }
                    } else {
                        println!("❌ Conexión cerrada por {}", nodo);
                        match contexto.conexion.lock() {
                            Ok(mut guard) => *guard = None,
                            Err(poisoned) => *poisoned.into_inner() = None,
                        }
                        match contexto.suscrito_a_ia.lock() {
                            Ok(mut guard) => *guard = false,
                            Err(poisoned) => *poisoned.into_inner() = false,
                        }
                        break;
                    }
                }
                Err(e) => {
                    println!("❌ Error al leer de {}: {}", nodo, e);
                    match contexto.conexion.lock() {
                        Ok(mut guard) => *guard = None,
                        Err(poisoned) => *poisoned.into_inner() = None,
                    }
                    match contexto.suscrito_a_ia.lock() {
                        Ok(mut guard) => *guard = false,
                        Err(poisoned) => *poisoned.into_inner() = false,
                    }
                    break;
                }
            }
        }
    }

    fn manejar_tipo_de_respuesta(
        items: &[ValorRESP],
        contexto: &Contexto,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let primer_elemento: Option<&ValorRESP> = items.first();
        if let Some(valor) = primer_elemento {
            match valor {
                ValorRESP::Array(_) => {
                    println!("Confirmación de suscripción recibida");
                }
                ValorRESP::BulkString(primer_valor_bulk_string) => {
                    if primer_valor_bulk_string == "message" && items.len() == 3 {
                        Self::manejar_respuesta_mensaje_canal(
                            items,
                            contexto,
                            emisor_mensajes_nodo,
                        );
                    }
                }
                otra_respuesta => {
                    println!(
                        "Descartando otro tipo de respuesta en items {:?}",
                        otra_respuesta
                    );
                }
            }
        }
    }

    fn manejar_respuesta_mensaje_canal(
        respuesta_mensaje_canal: &[ValorRESP],
        contexto: &Contexto,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        match respuesta_mensaje_canal {
            [
                ValorRESP::BulkString(_),
                ValorRESP::BulkString(nombre_canal),
                ValorRESP::BulkString(mensaje_canal),
            ] => {
                if nombre_canal == "ia" {
                    if let Some(tipo_evento) = obtener_tipo_evento(mensaje_canal) {
                        match tipo_evento {
                            "GENERATE_PROMPT" => Self::procesar_solicitud_ia_async(
                                mensaje_canal,
                                contexto,
                                emisor_mensajes_nodo,
                            ),
                            _ => println!("Descartando evento no manejado por IA: {}", tipo_evento),
                        }
                    } else {
                        println!("ERROR: el mensaje publicado no tiene el tipo de evento");
                    }
                }
            }
            _ => {
                println!(
                    "❌ Respuesta mensaje en canal inválida: {:?}",
                    respuesta_mensaje_canal
                );
            }
        }
    }

    fn procesar_solicitud_ia_async(
        evento: &str,
        contexto: &Contexto,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let evento_clone = evento.to_string();
        let cliente_ia_clone = Arc::clone(&contexto.cliente_ia);
        let emisor_clone = emisor_mensajes_nodo.clone();

        if let Err(e) = contexto.thread_pool.execute(move || {
            Self::procesar_solicitud_ia(&evento_clone, &cliente_ia_clone, &emisor_clone);
        }) {
            eprintln!("Error ejecutando trabajo en threadpool: {}", e);
        }
    }

    fn procesar_solicitud_ia(
        evento: &str,
        cliente_ia: &Arc<ClienteIA>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if let Some(request) = SolicitarGeneracionIA::deserializar(evento) {
            let respuesta_ia =
                cliente_ia.llamar_a_gemini(&request.prompt, &request.texto_seleccionado);

            let response_event = RespuestaGeneracionIA::new(
                request.usuario,
                request.prompt,
                request.texto_seleccionado,
                respuesta_ia.unwrap_or_else(|e| format!("Error: {}", e)),
            );

            let payload = response_event.serializar();

            let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
                ValorRESP::BulkString("PUBLISH".to_string()),
                ValorRESP::BulkString(request.documento_id),
                ValorRESP::BulkString(payload),
            ]);

            if let Err(e) = emisor_mensajes_nodo.send(mensaje_resp) {
                println!("Error enviando respuesta de IA: {}", e);
            }
        } else {
            eprintln!(
                "ERROR: no se pudo deserializar el evento SolicitarGeneracionIA: {}",
                evento
            );
        }
    }

    fn suscribirse_a_canal_ia(emisor_mensajes_nodo: &Sender<ValorRESP>) {
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("SUBSCRIBE".to_string()),
            ValorRESP::BulkString("ia".to_string()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
        println!("[ServicioIa] Suscripción a 'ia' enviada");
    }

    fn manejar_envio_mensaje_nodo(
        receptor_mensajes_nodo: Receiver<ValorRESP>,
        conexion: Conexion,
        crypto: Arc<CryptoCtx>,
    ) {
        while let Ok(msg) = receptor_mensajes_nodo.recv() {
            let serialized = ConstructorRESP::valor_resp_a_string(&msg);

            let arc_tcp_stream = match conexion.lock() {
                Ok(guard) => guard.clone(),
                Err(poisoned) => poisoned.into_inner().clone(),
            };

            if let Some(tcp_stream) = arc_tcp_stream {
                match tcp_stream.lock() {
                    Ok(mut tls) => {
                        let datos_encriptados =
                            crypto.encrypt_and_prefix_len(serialized.as_bytes());

                        if let Err(e) = tls.write_all(&datos_encriptados) {
                            println!("❌ Error enviando comando al nodo: {}", e);
                        }
                    }
                    Err(e) => {
                        println!("❌ No se pudo bloquear TLS para enviar: {}", e);
                    }
                }
            } else {
                println!("❌ No hay conexión activa para enviar mensaje: {:?}", msg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn test_threadpool_integration() {
        let counter = Arc::new(AtomicUsize::new(0));

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let counter_clone = Arc::clone(&counter);
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(10));
                    counter_clone.fetch_add(1, Ordering::SeqCst);
                })
            })
            .collect();

        for handle in handles {
            handle.join().unwrap();
        }

        assert_eq!(counter.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn test_servicio_ia_creation() {
        let mut cluster_map: ClusterMap = ClusterMap::new("none".to_string());
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG_CLUSTER);

        let conexion: Arc<Mutex<Option<Arc<Mutex<TcpStream>>>>> = Arc::new(Mutex::new(None));

        assert!(conexion.lock().unwrap().is_none());
        assert!(conexion.lock().is_ok());
    }

    #[test]
    fn test_contexto_creation() {
        let conexion: Arc<Mutex<Option<Arc<Mutex<TcpStream>>>>> = Arc::new(Mutex::new(None));
        let cluster_map = Arc::new(Mutex::new(ClusterMap::new("test".to_string())));
        let suscrito_a_ia = Arc::new(Mutex::new(false));

        assert!(conexion.lock().unwrap().is_none());
        assert!(!*suscrito_a_ia.lock().unwrap());
        assert!(cluster_map.lock().is_ok());
    }
}
