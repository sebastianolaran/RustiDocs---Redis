use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::nodo::Nodo;
use crate::nodo::procesador_cluster::procesador::procesar_mensaje_general;

use shared::protocolo_resp::ConstructorRESP;
use shared::protocolo_resp::excepciones::ExcepcionRESP;
use shared::protocolo_resp::valor_resp::ValorRESP;

pub fn iniciar_listener(self_arc: Arc<Mutex<Nodo>>) {
    let _logger = match self_arc.lock() {
        Ok(nodo) => Arc::clone(&nodo.logger),
        Err(_) => return,
    };

    let puerto = match self_arc.lock() {
        Ok(nodo) => nodo.get_puerto_gossip(),
        Err(_) => return,
    };

    let listener = match TcpListener::bind(("0.0.0.0", puerto)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[Nodo] No se pudo iniciar el listener: {}", e);
            return;
        }
    };

    let (tx, rx) = mpsc::channel::<TcpStream>();
    let nodo_clone = Arc::clone(&self_arc);

    let last_arrival = Arc::new(Mutex::new(None::<Instant>));
    let total_arrival_time = Arc::new(Mutex::new(Duration::ZERO));
    let arrival_count = Arc::new(Mutex::new(0u64));

    let total_response_time = Arc::new(Mutex::new(Duration::ZERO));
    let response_count = Arc::new(Mutex::new(0u64));

    let last_arrival_cl = Arc::clone(&last_arrival);
    let total_arrival_cl = Arc::clone(&total_arrival_time);
    let arrival_count_cl = Arc::clone(&arrival_count);

    // Hilo que recibe conexiones y las mete en la cola
    thread::spawn(move || {
        for stream in listener.incoming() {
            let now = Instant::now();

            if let Ok(mut last) = last_arrival_cl.lock() {
                if let Some(prev) = *last {
                    let delta = now.duration_since(prev);

                    if let Ok(mut total) = total_arrival_cl.lock() {
                        *total += delta;
                    }
                    if let Ok(mut count) = arrival_count_cl.lock() {
                        *count += 1;
                    }
                }
                *last = Some(now);
            }

            match stream {
                Ok(stream) => {
                    if tx.send(stream).is_err() {
                        eprintln!("[Nodo] Error al enviar conexión al canal");
                    }
                }
                Err(e) => {
                    eprintln!("[Nodo] Error de conexión entrante: {}", e);
                }
            }
        }
    });

    let total_response_cl = Arc::clone(&total_response_time);
    let response_count_cl = Arc::clone(&response_count);

    // Hilo que consume y procesa secuencialmente las conexiones
    thread::spawn(move || {
        for stream in rx {
            let nodo_clone = Arc::clone(&nodo_clone);
            let start = Instant::now();

            if let Err(e) = manejar_conexion(stream, Arc::clone(&nodo_clone)) {
                eprintln!("[Nodo] Error al manejar conexión: {}", e);
            }

            let elapsed = start.elapsed();

            if let Ok(mut total) = total_response_cl.lock() {
                *total += elapsed;
            }
            if let Ok(mut count) = response_count_cl.lock() {
                *count += 1;
            }
        }
    });
}

/// Maneja una conexión TCP entrante, leyendo datos RESP y procesando el mensaje recibido.
pub fn manejar_conexion(mut stream: TcpStream, nodo_arc: Arc<Mutex<Nodo>>) -> Result<(), String> {
    match leer_mensaje_completo(&mut stream) {
        Ok(mensaje) => {
            let mut nodo = nodo_arc
                .lock()
                .map_err(|_| "Error al obtener lock del nodo")?;
            if let Some(respuesta) = procesar_mensaje_general(mensaje, &mut nodo) {
                let serializado = ConstructorRESP::valor_resp_a_string(&respuesta);
                if let Err(e) = stream.write_all(serializado.as_bytes()) {
                    return Err(format!("Error al escribir en el stream: {}", e));
                }
            }
        }
        Err((e, buffer_total)) => {
            println!(
                "[DEBUG] Bytes recibidos con error: {:?}",
                String::from_utf8_lossy(&buffer_total)
            );
            return Err(format!("[GOSSIP] Error al parsear RESP: {:?}", e));
        }
    }
    Ok(())
}

/// Lee del stream hasta recibir un mensaje RESP completo o encontrar un error.
fn leer_mensaje_completo(stream: &mut TcpStream) -> Result<ValorRESP, (ExcepcionRESP, Vec<u8>)> {
    let mut buffer_total = Vec::new();
    let mut buffer = [0; 8192];

    let bytes_leidos = match stream.read(&mut buffer) {
        Ok(0) => return Err((ExcepcionRESP::CadenaVacia, buffer_total)),
        Ok(n) => n,
        Err(_) => return Err((ExcepcionRESP::CadenaVacia, buffer_total)),
    };

    buffer_total.extend_from_slice(&buffer[..bytes_leidos]);

    let string_recv = match std::str::from_utf8(&buffer_total) {
        Ok(s) => s,
        Err(_) => return Err((ExcepcionRESP::CadenaVacia, buffer_total)),
    };

    match ConstructorRESP::string_a_valor_resp(string_recv) {
        Ok(valor) => Ok(valor),
        Err(e) => Err((e, buffer_total)),
    }
}
