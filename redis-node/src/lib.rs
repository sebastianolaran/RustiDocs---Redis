pub mod almacenamiento;
pub mod nodo;
pub mod pubsub;
pub mod slot;

pub use nodo::Nodo;

use logger::Logger;
use shared::aes::{CRYPTO_KEY, CryptoCtx, PREFIX_LEN_BYTES};
use shared::cluster_map::RUTA_CONFIG_CLUSTER;
use shared::protocolo_resp::{ConstructorRESP, ValorRESP};
use shared::utils::obtener_direccion_config;
use std::io::{Error, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::{fs, thread};

#[derive(Debug)]
enum MensajeNodo {
    Solicitud {
        valor: ValorRESP,
        stream: Arc<Mutex<TcpStream>>,
        id_cliente: String,
    },
}

#[derive(Debug)]
enum LecturaError {
    ClienteDesconectado,

    Stream,
}

pub fn iniciar_servidor(ruta_config: &str, modo_reincorporado: bool) -> Result<(), Error> {
    let (direccion_nodo, id_nodo) = obtener_direccion_config(ruta_config)?;
    let mut log_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    log_dir.push("log");
    let _ = fs::create_dir_all(&log_dir);
    let log_path = log_dir.join(format!("nodo-{}.log", id_nodo));
    let logger = Arc::new(Logger::new(log_path));
    let crypto_ctx = Arc::new(CryptoCtx::new(*CRYPTO_KEY));
    let crypto_clone = Arc::clone(&crypto_ctx);
    let listener: TcpListener = TcpListener::bind(&direccion_nodo).map_err(|e| {
        logger.log_event(format!("Error al bindear {}: {}", direccion_nodo, e));
        e
    })?;

    println!("Servidor escuchando en {}", direccion_nodo);
    logger.log_event(format!("Servidor escuchando en {}", direccion_nodo));

    let (tx_nodo, rx_nodo) = mpsc::channel::<MensajeNodo>();
    {
        let logger_nodo = logger.clone();
        let crypto_clone = crypto_clone.clone();
        let dir_clone = direccion_nodo.clone();
        let id_clone = id_nodo.clone();
        let ruta_cluster = RUTA_CONFIG_CLUSTER.to_string();
        thread::spawn(move || {
            iniciar_procesamiento_mensajes_nodo(
                rx_nodo,
                logger_nodo,
                dir_clone,
                id_clone,
                ruta_cluster,
                modo_reincorporado,
                crypto_clone,
            );
        });
    }

    escuchar_conexiones_entrantes(listener, tx_nodo, logger, crypto_clone);
    Ok(())
}

fn iniciar_procesamiento_mensajes_nodo(
    rx_nodo: mpsc::Receiver<MensajeNodo>,
    logger: Arc<Logger>,
    direccion: String,
    id_nodo: String,
    ruta_config_cluster: String,
    modo_reincorporado: bool,
    crypto: Arc<CryptoCtx>,
) {
    let crypto_clone = Arc::clone(&crypto);
    let nodo_arc = Arc::new(Mutex::new(Nodo::new(
        id_nodo,
        direccion,
        logger.clone(),
        modo_reincorporado,
        crypto,
    )));
    Nodo::iniciar(Arc::clone(&nodo_arc));
    if !modo_reincorporado {
        Nodo::cargar_tabla_desde_config(&nodo_arc, &ruta_config_cluster);
    } else {
        Nodo::iniciar_sincronizacion_inicial(Arc::clone(&nodo_arc), &ruta_config_cluster);
    }
    for mensaje in rx_nodo {
        let MensajeNodo::Solicitud {
            valor,
            stream,
            id_cliente,
        } = mensaje;
        let persiste_aof = true;
        let mut nodo_guard = match nodo_arc.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                eprintln!(
                    "⚠️ Mutex envenenado al procesar mensaje en iniciar_procesamiento_mensajes_nodo: {:?}",
                    poisoned
                );
                poisoned.into_inner()
            }
        };
        let respuesta =
            nodo_guard.procesar_mensaje(valor, stream.clone(), &id_cliente, persiste_aof);

        logger.log_event(format!(
            "Respuesta del nodo para el cliente {}: {:?}",
            id_cliente, respuesta
        ));
        let respuesta_str = ConstructorRESP::valor_resp_a_string(&respuesta);
        let crypto_clone = Arc::clone(&crypto_clone);
        let _ = responder_al_cliente(stream, &respuesta_str, crypto_clone);
    }
}

fn escuchar_conexiones_entrantes(
    listener: TcpListener,
    tx_nodo: mpsc::Sender<MensajeNodo>,
    logger: Arc<Logger>,
    crypto: Arc<CryptoCtx>,
) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream_read) => {
                match stream_read.peer_addr() {
                    Ok(addr) => {
                        println!("Nueva conexión establecida: {}", addr);
                        logger.log_event(format!("Nueva conexión establecida: {}", addr));
                    }
                    Err(e) => {
                        println!("No se pudo obtener dirección del cliente: {}", e);
                        logger
                            .log_event(format!("No se pudo obtener dirección del cliente: {}", e));
                    }
                }

                let tx_clone = tx_nodo.clone();
                let logger_cliente = logger.clone();
                let stream_write = stream_read.try_clone().unwrap();

                let stream_arc = Arc::new(Mutex::new(stream_write));
                let cypto_clone = crypto.clone();
                thread::spawn(move || {
                    manejador_cliente(
                        stream_read,
                        stream_arc,
                        tx_clone,
                        logger_cliente,
                        cypto_clone,
                    );
                });
            }
            Err(e) => {
                eprintln!("Error al aceptar conexión: {}", e);
                logger.log_event(format!("Error al aceptar conexión: {}", e));
            }
        }
    }
}

fn manejador_cliente(
    stream_read: TcpStream,
    stream_write: Arc<Mutex<TcpStream>>,
    tx_nodo: mpsc::Sender<MensajeNodo>,
    logger: Arc<Logger>,
    crypto: Arc<CryptoCtx>,
) {
    if let Err(e) =
        manejar_lectura_y_procesamiento(&stream_read, &tx_nodo, &stream_write, &logger, &crypto)
    {
        logger.log_event(format!("❌ Error manejando cliente: {}", e));
    }

    logger.log_event("❌ Cliente desconectado".into());
}

fn leer_fragmento_mensaje(
    mut stream_read: &TcpStream,
    buffer: &mut [u8],
    logger: &Arc<Logger>,
) -> Result<usize, LecturaError> {
    match stream_read.read(buffer) {
        Ok(0) => {
            logger.log_event("Cliente desconectado".into());
            Err(LecturaError::ClienteDesconectado)
        }
        Ok(n) => Ok(n),
        Err(e) => {
            logger.log_event(format!("Error de lectura: {}", e));
            Err(LecturaError::Stream)
        }
    }
}

fn procesar_fragmento(
    datos: &[u8],
    acumulador_mensaje_resp: &mut String,
    tx_nodo: &mpsc::Sender<MensajeNodo>,
    stream_write: &Arc<Mutex<TcpStream>>,
) -> Result<(), String> {
    let cadena_resp = std::str::from_utf8(datos)
        .map_err(|e| format!("Error UTF-8 al interpretar datos del cliente: {}", e))?;

    acumulador_mensaje_resp.push_str(cadena_resp);

    while let Ok((valor, consumidos)) =
        ConstructorRESP::parsear_fragmentado(acumulador_mensaje_resp)
    {
        acumulador_mensaje_resp.drain(..consumidos);

        let id_cliente = match stream_write.lock() {
            Ok(s) => s
                .peer_addr()
                .map(|a| a.to_string())
                .unwrap_or_else(|_| "<desconocido>".into()),
            Err(_) => "<desconocido>".into(),
        };

        let msg = MensajeNodo::Solicitud {
            valor,
            stream: stream_write.clone(),
            id_cliente,
        };

        tx_nodo
            .send(msg)
            .map_err(|e| format!("Error enviando mensaje al nodo: {}", e))?;
    }

    Ok(())
}

fn manejar_lectura_y_procesamiento(
    stream_read: &TcpStream,
    tx_nodo: &mpsc::Sender<MensajeNodo>,
    stream_write: &Arc<Mutex<TcpStream>>,
    logger: &Arc<Logger>,
    crypto: &CryptoCtx,
) -> Result<(), String> {
    let mut acumulador_cifrado = Vec::new();
    let mut acumulador_mensaje_resp = String::new();
    let mut buffer = [0u8; 4096];

    loop {
        let n = match leer_fragmento_mensaje(stream_read, &mut buffer, logger) {
            Ok(n) => n,
            Err(e) => {
                return Err(format!("Error lectura stream: {:?}", e));
            }
        };

        acumulador_cifrado.extend_from_slice(&buffer[..n]);

        loop {
            if acumulador_cifrado.len() < PREFIX_LEN_BYTES {
                break;
            }

            let len_bytes = &acumulador_cifrado[..PREFIX_LEN_BYTES];
            let msg_len = u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;

            if acumulador_cifrado.len() < PREFIX_LEN_BYTES + msg_len {
                break;
            }

            let encrypted_msg =
                acumulador_cifrado[PREFIX_LEN_BYTES..PREFIX_LEN_BYTES + msg_len].to_vec();

            let decrypted_bytes = crypto
                .decrypt(&encrypted_msg)
                .map_err(|e| format!("Error desencriptando mensaje: {}", e))?;

            procesar_fragmento(
                &decrypted_bytes,
                &mut acumulador_mensaje_resp,
                tx_nodo,
                stream_write,
            )?;

            acumulador_cifrado.drain(..PREFIX_LEN_BYTES + msg_len);
        }
    }
}

fn responder_al_cliente(
    stream: Arc<Mutex<TcpStream>>,
    respuesta: &str,
    crypto: Arc<CryptoCtx>,
) -> std::io::Result<()> {
    let mut guard = stream
        .lock()
        .map_err(|_| std::io::Error::other("Lock error"))?;
    let datos_encriptados = crypto.encrypt_and_prefix_len(respuesta.as_bytes());
    guard
        .write_all(&datos_encriptados)
        .map_err(|e| std::io::Error::other(format!("Error al escribir respuesta: {}", e)))?;
    guard
        .flush()
        .map_err(|e| std::io::Error::other(format!("Error al enviar respuesta: {}", e)))?;
    Ok(())
}
