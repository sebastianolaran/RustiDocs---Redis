use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::nodo::gossip::estado::{
    TablaDeEstado, elegir_nodo_aleatorio_disponible, verificar_failovers, verificar_timeouts,
};
use crate::nodo::gossip::mensaje::NodoInfo;
use crate::nodo::gossip::network::enviar_ping_a_nodo;
use crate::nodo::gossip::utils::timestamp_actual;
use shared::protocolo_resp::{ConstructorRESP, ValorRESP};

use crate::Logger;

/// Envía un mensaje RESP a un nodo específico y devuelve la respuesta como ValorRESP.
pub fn enviar_mensaje_a_nodo(nodo: &NodoInfo, mensaje: &ValorRESP) -> Result<(), String> {
    let direccion = format!("{}:{}", nodo.ip, nodo.puerto_gossip);

    let mut addrs_iter = direccion
        .to_socket_addrs()
        .map_err(|_| format!("No se pudo resolver la dirección: {}", direccion))?;

    let addr = addrs_iter
        .next()
        .ok_or_else(|| format!("No se encontró ninguna dirección para {}", direccion))?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(1))
        .map_err(|e| format!("Error al conectar con {}: {}", direccion, e))?;

    let serializado = ConstructorRESP::valor_resp_a_string(mensaje);
    stream
        .write_all(serializado.as_bytes())
        .map_err(|e| format!("Error al enviar mensaje: {}", e))?;

    Ok(())
}

pub fn iniciar_sender(
    info_arc: Arc<Mutex<NodoInfo>>,
    tabla_arc: Arc<Mutex<TablaDeEstado>>,
    logger: Arc<Logger>,
) {
    let logger = Arc::clone(&logger);
    thread::spawn(move || {
        esperar_inicio_sender(&logger);

        loop {
            verificar_estado_local(&info_arc, &tabla_arc, &logger);
            realizar_ping_a_nodo(&info_arc, &tabla_arc, &logger);
            thread::sleep(Duration::from_millis(100));
        }
    });
}

fn esperar_inicio_sender(logger: &Logger) {
    logger.log_event("[GOSSIP] Espera inicial de 3s para iniciar sender iniciada...".to_string());
    thread::sleep(Duration::from_secs(3));
    logger.log_event("[GOSSIP] Espera inicial de 3s completada, iniciando sender".to_string());
}

fn verificar_estado_local(
    info_arc: &Arc<Mutex<NodoInfo>>,
    tabla_arc: &Arc<Mutex<TablaDeEstado>>,
    logger: &Arc<Logger>,
) {
    let info_guard = match info_arc.lock() {
        Ok(g) => g,
        Err(e) => {
            logger.log_event(format!("[ERROR] Fallo al obtener lock de info_arc: {}", e));
            thread::sleep(Duration::from_millis(2000));
            return;
        }
    };

    let mut tabla_guard = match tabla_arc.lock() {
        Ok(g) => g,
        Err(e) => {
            logger.log_event(format!("[ERROR] Fallo al obtener lock de tabla_arc: {}", e));
            thread::sleep(Duration::from_millis(2000));
            return;
        }
    };

    let info = info_guard.clone();
    verificar_timeouts(&info, &mut tabla_guard, logger);
    verificar_failovers(&info, &mut tabla_guard, logger);
}

fn realizar_ping_a_nodo(
    info_arc: &Arc<Mutex<NodoInfo>>,
    tabla_arc: &Arc<Mutex<TablaDeEstado>>,
    logger: &Arc<Logger>,
) {
    let self_id = match info_arc.lock() {
        Ok(g) => g.id.clone(),
        Err(e) => {
            logger.log_event(format!("[ERROR] No se pudo obtener self_id: {}", e));
            thread::sleep(Duration::from_millis(2000));
            return;
        }
    };

    match elegir_nodo_aleatorio_disponible(tabla_arc, &self_id) {
        Some(mut nodo_destino) => {
            nodo_destino.ultimo_ping = timestamp_actual();

            let info = match info_arc.lock() {
                Ok(g) => g.clone(),
                Err(e) => {
                    logger.log_event(format!(
                        "[ERROR] No se pudo obtener info para enviar ping: {}",
                        e
                    ));
                    thread::sleep(Duration::from_millis(2000));
                    return;
                }
            };

            let mut tabla = match tabla_arc.lock() {
                Ok(g) => g,
                Err(e) => {
                    logger.log_event(format!(
                        "[ERROR] No se pudo obtener tabla para enviar ping: {}",
                        e
                    ));
                    thread::sleep(Duration::from_millis(2000));
                    return;
                }
            };

            if let Err(err) = enviar_ping_a_nodo(&info, &nodo_destino, &mut tabla, logger) {
                logger.log_event(format!("[ENVIADOR] Fallo en envio de PING: {}", err));
            }
        }
        None => {
            logger.log_event(
                "[ENVIADOR][WARN] No hay nodos disponibles para enviar PING".to_string(),
            );
        }
    }
}
