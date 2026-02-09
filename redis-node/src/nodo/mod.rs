pub mod config;
pub mod gossip;
pub mod listener;
pub mod procesador_cluster;
pub mod replica_promotion;
pub mod sync;

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread, vec,
};

use gossip::mensaje::{EstadoNodo, NodoInfo, RolNodo};
use logger::Logger;
use replica_promotion::{election::ClusterSim, epoch::EpochManager};

use crate::{
    almacenamiento::Manager,
    nodo::sync::iniciar_sincronizacion,
    pubsub::broker::{PubSubBroker, ReadWrite},
};
use shared::{
    aes::CryptoCtx,
    protocolo_resp::{ConstructorRESP, ValorRESP},
};
use shared::{
    cluster_map::{ClusterMap, RUTA_CONFIG_CLUSTER},
    utils::{is_escritura, is_lectura, moved, parse_ini},
};

use procesador_cluster::{
    enviador::iniciar_sender, envio_persistencia_replicas::propagar_persistencia_a_replicas,
    envio_pubsub::propagar_publish_a_nodos,
};

use crate::nodo::gossip::estado::TablaDeEstado;

use crate::nodo::config::leer_configuracion;
use crate::nodo::listener::iniciar_listener;

pub struct Nodo {
    info: Arc<Mutex<NodoInfo>>,
    manager: Manager,
    pubsub_broker: PubSubBroker,
    cluster_map: ClusterMap,
    tabla_estado: Arc<Mutex<TablaDeEstado>>,
    logger: Arc<Logger>,
    cluster_sim: Arc<Mutex<Option<ClusterSim>>>,
    crypto_ctx: Arc<CryptoCtx>,
}

impl Nodo {
    pub fn new(
        id: String,
        ip: String,
        logger: Arc<Logger>,
        modo_reincorporado: bool,
        crypto_ctx: Arc<CryptoCtx>,
    ) -> Self {
        let mut cluster_map = ClusterMap::new(ip);
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG_CLUSTER);
        let nodo_info = Arc::new(Mutex::new(Nodo::cargar_info_nodo(
            id.to_string(),
            modo_reincorporado,
        )));
        let tabla_estado = Arc::new(Mutex::new(TablaDeEstado::default()));
        let logger_clone = logger.clone();
        let mut nodo = Nodo {
            info: nodo_info,
            manager: Manager::new(),
            pubsub_broker: PubSubBroker::new(),
            cluster_map,
            tabla_estado,
            logger,
            cluster_sim: Arc::new(Mutex::new(None)),
            crypto_ctx,
        };
        nodo.cargar_usuarios();
        nodo.cargar_aof(&logger_clone);
        nodo
    }

    pub fn iniciar(self_arc: Arc<Mutex<Nodo>>) {
        {
            let nodo = match self_arc.lock() {
                Ok(guard) => guard,
                Err(poisoned) => {
                    eprintln!(
                        "⚠️ Mutex envenenado al iniciar sender, recuperando estado: {:?}",
                        poisoned
                    );
                    return;
                }
            };
            let info = Arc::clone(&nodo.info);
            let tabla = Arc::clone(&nodo.tabla_estado);
            let logger = Arc::clone(&nodo.logger);
            iniciar_sender(info, tabla, logger);
        }

        let nodo_clone = Arc::clone(&self_arc);
        thread::spawn(move || {
            iniciar_listener(nodo_clone);
        });
    }

    pub fn cargar_tabla_desde_config(self_arc: &Arc<Mutex<Nodo>>, ruta_config: &str) {
        let nodo_guard = match self_arc.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                eprintln!(
                    "⚠️ Mutex envenenado al bloquear Nodo en cargar_tabla_desde_config: {:?}",
                    poisoned
                );
                poisoned.into_inner()
            }
        };

        let id_actual = match nodo_guard.info.lock() {
            Ok(info_guard) => info_guard.id.to_string(),
            Err(poisoned) => {
                eprintln!(
                    "⚠️ Mutex envenenado al bloquear info en cargar_tabla_desde_config: {:?}",
                    poisoned
                );
                poisoned.into_inner().id.to_string()
            }
        };

        let configs = match leer_configuracion(ruta_config) {
            Ok(cfgs) => cfgs,
            Err(e) => {
                eprintln!(
                    "❌ Error al leer configuración desde '{}': {}. Abortando actualización de tabla.",
                    ruta_config, e
                );
                return;
            }
        };

        let mut tabla_guard = match nodo_guard.tabla_estado.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                eprintln!(
                    "⚠️ Mutex envenenado al bloquear tabla_estado: {:?}.",
                    poisoned
                );
                poisoned.into_inner()
            }
        };

        for nodo_config in configs {
            if nodo_config.id == id_actual {
                continue;
            }

            let nuevo = NodoInfo {
                id: nodo_config.id.to_string(),
                ip: nodo_config.ip.to_string(),
                puerto: nodo_config.port,
                puerto_gossip: nodo_config.node_port,
                estado: EstadoNodo::Ok,
                ultimo_ping: 0,
                ultimo_pong: 0,
                flags: vec![],
                rol: if nodo_config.replica_of.is_empty() {
                    RolNodo::Master
                } else {
                    RolNodo::Replica(nodo_config.replica_of.to_string())
                },
                epoch_manager: EpochManager::new(0, 0, 0),
                slots: vec![(nodo_config.slots_init, nodo_config.slots_end)],
            };

            tabla_guard.nodos.insert(nuevo.id.to_string(), nuevo);
        }
    }

    pub fn iniciar_sincronizacion_inicial(nodo_arc: Arc<Mutex<Nodo>>, ruta: &str) {
        iniciar_sincronizacion(nodo_arc, ruta);
    }

    pub fn sincronizar_cluster_map(&mut self) {
        let tabla = match self.tabla_estado.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                eprintln!(
                    "⚠️ Mutex envenenado al bloquear `tabla_estado`: {:?}",
                    poisoned
                );
                poisoned.into_inner()
            }
        };
        let resumen = self.obtener_resumen_estado_nodos(&tabla.nodos);
        self.cluster_map.sincronizar_con_tabla_estado(resumen);
    }

    pub fn get_id(&self) -> u32 {
        let id_str = match self.info.lock() {
            Ok(guard) => guard.get_id().to_string(),
            Err(poisoned) => {
                eprintln!("⚠️ Mutex envenenado al obtener ID de nodo");
                poisoned.into_inner().get_id().to_string()
            }
        };

        match id_str.parse::<u32>() {
            Ok(id) => id,
            Err(e) => {
                eprintln!(
                    "❌ Formato de ID inválido (‘{}’) al parsear u32: {}. Devolviendo 0.",
                    id_str, e
                );
                0
            }
        }
    }

    pub fn get_ip(&self) -> String {
        match self.info.lock() {
            Ok(guard) => guard.get_ip().to_string(),
            Err(poisoned) => {
                eprintln!("⚠️ Mutex envenenado al obtener IP de nodo");
                poisoned.into_inner().get_ip().to_string()
            }
        }
    }

    pub fn get_puerto_gossip(&self) -> u16 {
        match self.info.lock() {
            Ok(guard) => guard.puerto_gossip,
            Err(poisoned) => {
                eprintln!("⚠️ Mutex envenenado al obtener puerto_gossip");
                poisoned.into_inner().puerto_gossip
            }
        }
    }

    pub fn get_manager(&self) -> &Manager {
        &self.manager
    }

    pub fn get_cluster_map(&self) -> &ClusterMap {
        &self.cluster_map
    }

    pub fn actualizar_cluster_map(
        &mut self,
        id: String,
        ip: String,
        inicio: u16,
        fin: u16,
        rol: String,
        activo: bool,
    ) {
        self.cluster_map
            .actualizar_cluster_map(id, ip, inicio, fin, rol, activo);
    }

    pub fn get_logger(&self) -> &Logger {
        &self.logger
    }

    pub fn cargar_info_nodo(id: String, modo_reincorporado: bool) -> NodoInfo {
        let base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let full_path = base_path.join("config/redis.conf");

        if !full_path.exists() {
            eprintln!("❌ El archivo no existe en la ruta: {:?}", full_path);
            return NodoInfo::default();
        }

        let contents = match fs::read_to_string(&full_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("❌ Error al leer '{}': {}", full_path.display(), e);
                return NodoInfo::default();
            }
        };

        let secciones = parse_ini(&contents);

        let id_buscado = match id.parse::<u32>() {
            Ok(valor) => valor,
            Err(e) => {
                eprintln!(
                    "⚠️ Formato de 'id' invalido (‘{}’): {}. Usando 0 por defecto.",
                    id, e
                );
                0
            }
        };
        for mapa in secciones {
            if let Some(nodo_info) =
                Self::construir_info_nodo(&mapa, id_buscado, &id, modo_reincorporado)
            {
                return nodo_info;
            }
        }

        eprintln!("⚠️ No se encontró nodo con id: {}", id);
        NodoInfo::default()
    }

    fn get_str(key: &str, default: &str, mapa: &HashMap<String, String>) -> String {
        match mapa.get(key) {
            Some(v) if !v.is_empty() => v.to_string(),
            _ => default.to_string(),
        }
    }

    fn parse_u16(key: &str, default: u16, mapa: &HashMap<String, String>) -> u16 {
        match mapa.get(key) {
            Some(v) => match v.parse::<u16>() {
                Ok(x) => x,
                Err(_) => default,
            },
            None => default,
        }
    }

    fn construir_info_nodo(
        mapa: &HashMap<String, String>,
        id_buscado: u32,
        id_original: &str,
        modo_reincorporado: bool,
    ) -> Option<NodoInfo> {
        let id_sec = match mapa.get("id") {
            Some(s) => match s.parse::<u32>() {
                Ok(n) => n,
                Err(_) => return None,
            },
            None => return None,
        };
        if id_sec != id_buscado {
            return None;
        }

        let ip = Self::get_str("ip", "127.0.0.1", mapa);
        let puerto = Self::parse_u16("port", 6379, mapa);
        let puerto_gossip = Self::parse_u16("node_port", 0, mapa);

        let rol = if modo_reincorporado {
            RolNodo::Replica(id_original.to_string())
        } else {
            match mapa.get("role").map(|s| s.as_str()) {
                Some("master") => RolNodo::Master,
                _ => {
                    let rep_of = match mapa.get("replica_of") {
                        Some(r) if !r.is_empty() => r.to_string(),
                        _ => String::new(),
                    };
                    RolNodo::Replica(rep_of)
                }
            }
        };

        let slots_init = Self::parse_u16("slots_init", 0, mapa);
        let slots_end = Self::parse_u16("slots_end", 0, mapa);

        Some(NodoInfo::new(
            id_original.to_string(),
            ip,
            puerto,
            puerto_gossip,
            rol,
            vec![(slots_init, slots_end)],
        ))
    }

    pub fn procesar_mensaje(
        &mut self,
        mensaje: ValorRESP,
        stream: Arc<Mutex<dyn ReadWrite>>,
        id_cliente: &str,
        persiste_aof: bool,
    ) -> ValorRESP {
        if let ValorRESP::Array(items) = mensaje {
            if let Some(ValorRESP::BulkString(comando)) = items.first() {
                self.logger.log_event(format!(
                    "Procesando comando: {} desde cliente: {}",
                    comando, id_cliente
                ));
                match comando.to_uppercase().as_str() {
                    "PING" => ValorRESP::SimpleString("PONG".to_string()),

                    "SET" | "GET" | "DEL" | "EXISTS" | "INCR" | "DECR" | "APPEND" | "LPUSH"
                    | "RPUSH" | "LPOP" | "RPOP" | "LRANGE" | "LLEN" | "SADD" | "SMEMBERS"
                    | "SISMEMBER" | "SCARD" => {
                        self.procesar_mensajes_duenio(&items, comando, persiste_aof)
                    }

                    "SUBSCRIBE" | "UNSUBSCRIBE" | "PUBLISH" => {
                        self.procesar_pubsub(&items, stream, id_cliente)
                    }

                    _ => ValorRESP::SimpleError("ERR".to_string(), "unknown command".to_string()),
                }
            } else {
                self.logger.log_event(format!(
                    "Error: mensaje no contiene un comando válido desde cliente: {}",
                    id_cliente
                ));
                ValorRESP::SimpleError("ERR".to_string(), "invalid command format".to_string())
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "expected array".to_string())
        }
    }

    fn procesar_mensaje_aof(&mut self, mensaje: ValorRESP) {
        if let ValorRESP::Array(items) = mensaje {
            if let Some(ValorRESP::BulkString(comando)) = items.first() {
                match comando.to_uppercase().as_str() {
                    "SET" | "DEL" | "EXISTS" | "INCR" | "DECR" | "APPEND" => {
                        self.procesar_string(&items, false);
                    }
                    "LPUSH" | "RPUSH" | "LPOP" | "RPOP" => {
                        self.procesar_lista(&items, false);
                    }
                    "SADD" | "SMEMBERS" | "SISMEMBER" | "SCARD" => {
                        self.procesar_hashset(&items, false);
                    }
                    _ => {
                        println!("Comando no reconocido en AOF: {:?}", comando);
                    }
                }
            }
        }
    }

    pub fn procesar_mensaje_data_replication(&mut self, mensaje: &ValorRESP) {
        if let ValorRESP::Array(items) = mensaje {
            if let Some(ValorRESP::BulkString(comando)) = items.first() {
                match comando.to_uppercase().as_str() {
                    "SET" | "DEL" | "EXISTS" | "INCR" | "DECR" | "APPEND" => {
                        self.procesar_string(items, true);
                    }
                    "LPUSH" | "RPUSH" | "LPOP" | "RPOP" => {
                        self.procesar_lista(items, true);
                    }
                    "SADD" | "SMEMBERS" | "SISMEMBER" | "SCARD" => {
                        self.procesar_hashset(items, true);
                    }
                    _ => {
                        println!("Comando no reconocido en data replication: {:?}", comando);
                    }
                }
            }
        }
    }

    fn procesar_mensajes_duenio(
        &mut self,
        items: &[ValorRESP],
        comando: &str,
        persiste_aof: bool,
    ) -> ValorRESP {
        let clave = match items.get(1) {
            Some(ValorRESP::BulkString(key)) => key,
            _ => return ValorRESP::SimpleError("ERR".into(), "invalid key format".into()),
        };

        let slot = self.cluster_map.obtener_numero_slot(clave);

        {
            let tabla_guard = match self.tabla_estado.lock() {
                Ok(g) => g,
                Err(poisoned) => {
                    eprintln!(
                        "⚠️ Mutex envenenado al bloquear tabla_estado: {:?}.",
                        poisoned
                    );
                    poisoned.into_inner()
                }
            };
            let info_nodos = self.obtener_resumen_estado_nodos(&tabla_guard.nodos);
            self.cluster_map.sincronizar_con_tabla_estado(info_nodos);
        };

        let ip_master = match self.cluster_map.obtener_duenio_de_slot_escritura(clave) {
            Some(ip) => ip,
            None => {
                eprintln!("⚠️ No se pudo obtener dueño de slot, usando <IP_DESCONOCIDA>.");
                "<IP_DESCONOCIDA>".to_string()
            }
        };

        if is_escritura(comando) {
            let (ip, puerto) = {
                let info_guard = match self.info.lock() {
                    Ok(g) => g,
                    Err(poisoned) => {
                        eprintln!(
                            "⚠️ Mutex envenenado al bloquear info para escritura: {:?}.",
                            poisoned
                        );
                        poisoned.into_inner()
                    }
                };
                (info_guard.get_ip().to_string(), info_guard.puerto)
            };

            if !self.cluster_map.puede_escribir(clave, &ip, puerto) {
                return moved(ip_master, slot, items);
            }

            let respuesta_comando = match comando {
                "SET" | "DEL" | "INCR" | "DECR" | "APPEND" => {
                    self.procesar_string(items, persiste_aof)
                }
                "LPUSH" | "RPUSH" | "LPOP" | "RPOP" => self.procesar_lista(items, persiste_aof),
                "SADD" => self.procesar_hashset(items, persiste_aof),
                _ => ValorRESP::SimpleError("ERR".into(), "unknown write command".into()),
            };

            let info = match self.info.lock() {
                Ok(guard) => guard,
                Err(poisoned) => {
                    eprintln!("⚠️ Mutex envenenado al bloquear `info`: {:?}", poisoned);
                    poisoned.into_inner()
                }
            };

            let tabla = match self.tabla_estado.lock() {
                Ok(guard) => guard,
                Err(poisoned) => {
                    eprintln!(
                        "⚠️ Mutex envenenado al bloquear `tabla_estado`: {:?}",
                        poisoned
                    );
                    poisoned.into_inner()
                }
            };

            match &respuesta_comando {
                ValorRESP::SimpleError(_, _) => {}
                _ => {
                    propagar_persistencia_a_replicas(
                        &info,
                        &tabla,
                        items,
                        self.cluster_map.obtener_id_replicas_de_slot(clave),
                    );
                }
            }

            return respuesta_comando;
        }

        if is_lectura(comando) {
            if !self.cluster_map.es_duenio_de_slot(clave) {
                return moved(ip_master, slot, items);
            }

            return match comando {
                "GET" | "EXISTS" => self.procesar_string(items, persiste_aof),
                "LRANGE" | "LLEN" => self.procesar_lista(items, persiste_aof),
                "SMEMBERS" | "SISMEMBER" | "SCARD" => self.procesar_hashset(items, persiste_aof),
                _ => {
                    // nunca debería llegar aquí porque is_lectura lo cubre
                    ValorRESP::SimpleError("ERR".into(), "unknown read command".into())
                }
            };
        }
        ValorRESP::SimpleError("ERR".into(), format!("unknown command '{}'", comando))
    }

    pub fn obtener_resumen_estado_nodos(
        &self,
        tabla_estado: &HashMap<String, NodoInfo>,
    ) -> Vec<(String, bool, String)> {
        tabla_estado
            .iter()
            .map(|(_id, nodo_info)| {
                let direccion = format!("{}:{}", nodo_info.ip, nodo_info.puerto);
                let activo = nodo_info.estado != EstadoNodo::Fail;
                let rol = match nodo_info.rol {
                    RolNodo::Master => "master".to_string(),
                    RolNodo::Replica(_) => "slave".to_string(),
                };
                (direccion, activo, rol)
            })
            .collect()
    }

    fn procesar_string(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if let Some(ValorRESP::BulkString(comando)) = items.first() {
            match comando.to_uppercase().as_str() {
                "SET" => self.procesar_set(items, persiste_aof),
                "GET" => self.procesar_get(items),
                "DEL" => self.procesar_del(items, persiste_aof),
                "EXISTS" => self.procesar_exist(items),
                "INCR" => self.procesar_incremento(items, persiste_aof),
                "DECR" => self.procesar_decremento(items, persiste_aof),
                "APPEND" => self.procesar_append(items, persiste_aof),
                _ => {
                    ValorRESP::SimpleError("ERR".to_string(), "unknown string command".to_string())
                }
            }
        } else {
            ValorRESP::SimpleError(
                "ERR".to_string(),
                "invalid string command format".to_string(),
            )
        }
    }

    fn procesar_lista(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if let Some(ValorRESP::BulkString(comando)) = items.first() {
            match comando.to_uppercase().as_str() {
                "LPUSH" => self.procesar_lpush(items, persiste_aof),
                "RPUSH" => self.procesar_rpush(items, persiste_aof),
                "LPOP" => self.procesar_lpop(items, persiste_aof),
                "RPOP" => self.procesar_rpop(items, persiste_aof),
                "LRANGE" => self.procesar_lrange(items),
                "LLEN" => self.procesar_llen(items),
                _ => ValorRESP::SimpleError("ERR".to_string(), "unknown list command".to_string()),
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "invalid list command format".to_string())
        }
    }

    fn procesar_hashset(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if let Some(ValorRESP::BulkString(comando)) = items.first() {
            match comando.to_uppercase().as_str() {
                "SADD" => self.procesar_ssadd(items, persiste_aof),
                "SMEMBERS" => self.procesar_smembers(items),
                "SISMEMBER" => self.procesar_sismember(items),
                "SCARD" => self.procesar_scard(items),
                _ => ValorRESP::SimpleError("ERR".to_string(), "unknown set command".to_string()),
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "invalid set command format".to_string())
        }
    }

    fn procesar_pubsub(
        &mut self,
        items: &[ValorRESP],
        stream: Arc<Mutex<dyn ReadWrite>>,
        id_cliente: &str,
    ) -> ValorRESP {
        if let Some(ValorRESP::BulkString(comando)) = items.first() {
            match comando.to_uppercase().as_str() {
                "SUBSCRIBE" => self.procesar_subscribe(items, stream, id_cliente),
                "UNSUBSCRIBE" => self.procesar_unsubscribe(items, id_cliente),
                "PUBLISH" => self.procesar_publish(items),
                _ => {
                    ValorRESP::SimpleError("ERR".to_string(), "unknown pub/sub command".to_string())
                }
            }
        } else {
            ValorRESP::SimpleError(
                "ERR".to_string(),
                "invalid pub/sub command format".to_string(),
            )
        }
    }
    /*  ----------------------------------------------------------------------------------------------------------------------------------------  */
    /* Comandos para strings */

    fn procesar_set(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() < 3 {
            self.logger.log_event(
                "El comando SET no tiene los suficientes argumentos para ser ejecutado".to_string(),
            );
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'set' command".to_string(),
            );
        }

        let key = match &items[1] {
            ValorRESP::BulkString(k) => k,
            _ => {
                self.logger
                    .log_event("El comando SET recibio una key invalida".to_string());
                return ValorRESP::SimpleError(
                    "ERR".to_string(),
                    "syntax error: expected BulkString as key".to_string(),
                );
            }
        };

        let mut value = String::new();
        for item in &items[2..] {
            match item {
                ValorRESP::BulkString(s) => {
                    if !value.is_empty() {
                        value.push(' ');
                    }
                    value.push_str(s);
                }
                _ => {
                    return ValorRESP::SimpleError(
                        "ERR".to_string(),
                        "syntax error: all values must be BulkString".to_string(),
                    );
                }
            }
        }

        self.manager
            .asignar_string(key.to_string(), value.to_string());
        if persiste_aof {
            self.guardar_aof(items);
        }
        self.logger
            .log_event(format!("El comando SET fue procesado: {} = {}", key, value));
        ValorRESP::SimpleString("OK".to_string())
    }

    fn procesar_get(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() < 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'get' command".to_string(),
            );
        }

        let mut palabra = String::new();
        for item in items.iter().skip(1) {
            match item {
                ValorRESP::BulkString(key) => palabra.push_str(key),
                _ => {
                    return ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string());
                }
            }
        }

        if let Some(value) = self.manager.obtener_string(palabra.to_string()) {
            self.logger.log_event(format!(
                "El comando GET fue procesado: {} = {}",
                palabra, value
            ));
            ValorRESP::Array(vec![
                ValorRESP::BulkString(palabra.to_string()),
                ValorRESP::BulkString(value.to_string()),
            ])
        } else {
            self.logger
                .log_event(format!("El comando GET no encontro la key {}", palabra));
            ValorRESP::Null
        }
    }

    fn procesar_del(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() != 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'del' command".to_string(),
            );
        }
        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            self.manager.eliminar_string(key.to_string());
            if persiste_aof {
                self.guardar_aof(items);
            }
            self.logger
                .log_event(format!("El comando DEL fue procesado: {}", key));
            ValorRESP::Integer(1)
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_exist(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() < 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'exists' command".to_string(),
            );
        }
        let mut count = 0;
        for item in items.iter().skip(1) {
            if let ValorRESP::BulkString(key) = item {
                if self.manager.existe_string(key.to_string()) {
                    count += 1;
                }
            } else {
                return ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string());
            }
        }

        self.logger.log_event(format!(
            "El comando EXISTS fue procesado, se encontraron {} keys",
            count
        ));
        ValorRESP::Integer(count)
    }

    fn procesar_incremento(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() != 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'increment' command".to_string(),
            );
        }
        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            self.manager.incrementar_string(key.to_string());
            if persiste_aof {
                self.guardar_aof(items);
            }

            self.manager
                .obtener_string(key.to_string())
                .and_then(|s| s.parse::<i64>().ok())
                .map_or_else(
                    || ValorRESP::SimpleError("ERR".to_string(), "invalid value".to_string()),
                    ValorRESP::Integer,
                )
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_decremento(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() != 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'decrement' command".to_string(),
            );
        }
        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            self.manager.decrementar_string(key.to_string());
            if persiste_aof {
                self.guardar_aof(items);
            }
            self.manager
                .obtener_string(key.to_string())
                .and_then(|s| s.parse::<i64>().ok())
                .map_or_else(
                    || ValorRESP::SimpleError("ERR".to_string(), "invalid value".to_string()),
                    ValorRESP::Integer,
                )
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_append(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() != 3 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'append' command".to_string(),
            );
        }
        if let (Some(ValorRESP::BulkString(key)), Some(ValorRESP::BulkString(value))) =
            (items.get(1), items.get(2))
        {
            self.manager
                .anidar_string(key.to_string(), value.to_string());
            if let Some(contenido) = self.manager.obtener_string(key.to_string()) {
                if persiste_aof {
                    self.guardar_aof(items);
                }
                self.logger.log_event(format!(
                    "El comando APPEND fue ejecutado con la clave: {} y el valor: {}",
                    key, contenido
                ));
                ValorRESP::Integer(contenido.len() as i64)
            } else {
                ValorRESP::SimpleError("ERR".to_string(), "internal error".to_string())
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    /* Comando para listas */

    fn procesar_lpush(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() < 3 {
            self.logger
                .log_event("El comando LPUSH tiene argumentos invalidos".to_string());
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'lpush' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            // Extraemos los valores desde el índice 2 en adelante
            let mut valores = Vec::new();
            for item in &items[2..] {
                if let ValorRESP::BulkString(valor) = item {
                    valores.push(valor.to_string());
                } else {
                    return ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string());
                }
            }
            //Veo si existe la lista, si no existe la creo
            if !self.manager.existe_lista(key.to_string()) {
                self.manager.asignar_lista(key.clone(), valores);
            } else {
                // Si ya existe la lista, solo agrego los nuevos elementos
                self.manager
                    .agregar_a_lista_inicio(key.to_string(), valores);
            }
            // Devolver cuántos elementos se insertaron
            if persiste_aof {
                self.guardar_aof(items);
            }
            self.logger.log_event(format!(
                "El comando LPUSH fue ejecutado con la clave: {}",
                key
            ));
            match self.manager.obtener_largo_lista(key.to_string()) {
                Some(length) => ValorRESP::Integer(length as i64),
                None => ValorRESP::SimpleError("ERR".to_string(), "list not found".to_string()),
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_rpush(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() < 3 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'rpush' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            // Extraemos los valores desde el índice 2 en adelante
            let mut valores = Vec::new();
            for item in &items[2..] {
                if let ValorRESP::BulkString(valor) = item {
                    valores.push(valor.to_string());
                } else {
                    return ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string());
                }
            }
            //Veo si existe la lista, si no existe la creo
            if !self.manager.existe_lista(key.to_string()) {
                self.manager.asignar_lista(key.to_string(), valores);
            } else {
                // Si ya existe la lista, solo agrego los nuevos elementos
                self.manager.agregar_a_lista_final(key.to_string(), valores);
            }
            if persiste_aof {
                self.guardar_aof(items);
            }
            // Devolver cuántos elementos se insertaron
            self.logger.log_event(format!(
                "El comando RPUSH fue ejecutado con la clave: {} ",
                key
            ));
            match self.manager.obtener_largo_lista(key.to_string()) {
                Some(length) => ValorRESP::Integer(length as i64),
                None => ValorRESP::SimpleError("ERR".to_string(), "list not found".to_string()),
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_lpop(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() < 2 || items.len() > 3 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'lpop' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            let count = if let Some(ValorRESP::Integer(n)) = items.get(2) {
                *n as usize
            } else {
                1
            };

            let valores = self
                .manager
                .eliminar_de_lista_primero(key.to_string(), count);
            if persiste_aof {
                self.guardar_aof(items);
            }
            match valores.len() {
                0 => {
                    self.logger.log_event(format!(
                        "El comando LPOP fue ejecutado con la llave {} y devolvio NULL",
                        key
                    ));
                    ValorRESP::Null
                }
                1 => {
                    self.logger.log_event(format!(
                        "El comando LPOP fue ejecutado con la llave {} y devolvio {}",
                        key, valores[0]
                    ));
                    ValorRESP::BulkString(valores[0].to_string())
                }
                _ => {
                    self.logger.log_event(format!(
                        "El comando LPOP fue ejecutado con la llave {} y devolvio {:?}",
                        key, valores
                    ));
                    ValorRESP::Array(valores.into_iter().map(ValorRESP::BulkString).collect())
                }
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_rpop(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() < 2 || items.len() > 3 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'rpop' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            let count = if let Some(ValorRESP::Integer(n)) = items.get(2) {
                *n as usize
            } else {
                1
            };

            let valores = self
                .manager
                .eliminar_de_lista_ultimo(key.to_string(), count);
            if persiste_aof {
                self.guardar_aof(items);
            }
            match valores.len() {
                0 => {
                    self.logger.log_event(format!(
                        "El comando RPOP fue ejecutado con la llave {} y devolvio NULL",
                        key
                    ));
                    ValorRESP::Null
                }
                1 => {
                    self.logger.log_event(format!(
                        "El comando RPOP fue ejecutado con la llave {} y devolvio {}",
                        key, valores[0]
                    ));
                    ValorRESP::BulkString(valores[0].to_string())
                }
                _ => {
                    self.logger.log_event(format!(
                        "El comando RPOP fue ejecutado con la llave {} y devolvio {:?}",
                        key, valores
                    ));
                    ValorRESP::Array(valores.into_iter().map(ValorRESP::BulkString).collect())
                }
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_lrange(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() != 4 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'lrange' command".to_string(),
            );
        }

        if let (
            Some(ValorRESP::BulkString(key)),
            Some(ValorRESP::BulkString(start_str)),
            Some(ValorRESP::BulkString(end_str)),
        ) = (items.get(1), items.get(2), items.get(3))
        {
            let start = match start_str.parse::<isize>() {
                Ok(n) => n,
                Err(_) => {
                    return ValorRESP::SimpleError(
                        "ERR".to_string(),
                        "start index is not a valid integer".to_string(),
                    );
                }
            };

            let end = match end_str.parse::<isize>() {
                Ok(n) => n,
                Err(_) => {
                    return ValorRESP::SimpleError(
                        "ERR".to_string(),
                        "end index is not a valid integer".to_string(),
                    );
                }
            };

            if let Some(valores) = self.manager.obtener_lista(key.to_string()) {
                let len = valores.len() as isize;

                // Interpretar índices negativos
                let mut real_start = if start < 0 { len + start } else { start };
                let mut real_end = if end < 0 { len + end } else { end };

                // Ajustar bordes
                if real_start < 0 {
                    real_start = 0;
                }
                if real_end >= len {
                    real_end = len - 1;
                }

                // Si el rango no es válido, devolver lista vacía
                if real_start > real_end || real_start >= len {
                    return ValorRESP::Array(vec![]);
                }

                let start_usize = real_start as usize;
                let end_usize = real_end as usize;

                let rango = &valores[start_usize..=end_usize];
                self.logger.log_event(format!(
                    "El comando LRANGE fue ejecutado con la llave {} y devolvio {:?}",
                    key, rango
                ));
                ValorRESP::Array(
                    std::iter::once(ValorRESP::BulkString(key.to_string()))
                        .chain(rango.iter().map(|s| ValorRESP::BulkString(s.to_string())))
                        .collect(),
                )
            } else {
                ValorRESP::Null
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_llen(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() != 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'llen' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            if let Some(length) = self.manager.obtener_largo_lista(key.to_string()) {
                self.logger.log_event(format!(
                    "El comando LLEN fue ejecutado con la llave {} y devolvio {}",
                    key, length
                ));
                ValorRESP::Integer(length as i64)
            } else {
                self.logger.log_event(format!(
                    "El comando LLEN fue ejecutado con la llave {} y devolvio NULL",
                    key
                ));
                ValorRESP::Null
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    /*Comandos para sets */

    fn procesar_ssadd(&mut self, items: &[ValorRESP], persiste_aof: bool) -> ValorRESP {
        if items.len() < 3 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'sadd' command".to_string(),
            );
        }

        // Extraemos la clave
        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            let mut valores = Vec::new();

            for item in &items[2..] {
                if let ValorRESP::BulkString(valor) = item {
                    valores.push(valor.to_string());
                } else {
                    return ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string());
                }
            }

            if !self.manager.existe_set(key.to_string()) {
                self.manager
                    .asignar_set(key.to_string(), valores.into_iter().collect());
            } else {
                self.manager.agregar_a_set(key.to_string(), valores);
            }
            if persiste_aof {
                self.guardar_aof(items);
            }
            match self.manager.obtener_cantidad_elementos_set(key.to_string()) {
                Some(length) => {
                    self.logger.log_event(format!(
                        "El comando SADD fue ejecutado con la clave: {} y se agregaron {} elementos",
                        key, length
                    ));
                    ValorRESP::Integer(length as i64)
                }
                None => {
                    self.logger.log_event(format!(
                        "El comando SADD fue ejecutado con la clave: {} pero no se encontraron elementos",
                        key
                    ));
                    ValorRESP::SimpleError("ERR".to_string(), "set not found".to_string())
                }
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_smembers(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() != 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'smembers' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            if let Some(valores) = self.manager.obtener_set(key.to_string()) {
                let key = key.to_string();
                self.logger.log_event(format!(
                    "El comando SMEMBERS fue ejecutado con la clave: {} y devolvio {} elementos",
                    key,
                    valores.len()
                ));
                ValorRESP::Array(vec![
                    ValorRESP::BulkString(key),
                    ValorRESP::Array(
                        valores
                            .iter()
                            .map(|s| ValorRESP::BulkString(s.to_string()))
                            .collect(),
                    ),
                ])
            } else {
                self.logger.log_event(format!(
                    "El comando SMEMBERS fue ejecutado con la clave: {} pero no se encontraron elementos",
                    key
                ));
                ValorRESP::Array(vec![
                    ValorRESP::BulkString(key.to_string()),
                    ValorRESP::Null,
                ])
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_sismember(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() != 3 {
            ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'sismember' command".to_string(),
            )
        } else if let (Some(ValorRESP::BulkString(key)), Some(ValorRESP::BulkString(member))) =
            (items.get(1), items.get(2))
        {
            // Verificar si el set existe y si el miembro está presente en el set
            if self.manager.existe_set(key.to_string())
                && self
                    .manager
                    .verifico_existente_en_set(key.to_string(), member.to_string())
            {
                self.logger.log_event(format!(
                    "El comando SISMEMBER fue ejecutado con la clave: {} y el miembro: {} existe",
                    key, member
                ));

                ValorRESP::Array(vec![
                    ValorRESP::BulkString(key.to_string()),
                    ValorRESP::BulkString(member.to_string()),
                    ValorRESP::Integer(1),
                ])
            } else {
                self.logger.log_event(format!(
                    "El comando SISMEMBER fue ejecutado con la clave: {} y el miembro: {} no existe",
                    key, member
                ));
                ValorRESP::Array(vec![
                    ValorRESP::BulkString(key.to_string()),
                    ValorRESP::BulkString(member.to_string()),
                    ValorRESP::Integer(0),
                ])
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    fn procesar_scard(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() != 2 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'scard' command".to_string(),
            );
        }

        if let Some(ValorRESP::BulkString(key)) = items.get(1) {
            if let Some(length) = self.manager.obtener_cantidad_elementos_set(key.to_string()) {
                self.logger.log_event(format!(
                    "El comando SCARD fue ejecutado con la clave: {} y devolvio {} elementos",
                    key, length
                ));
                ValorRESP::Integer(length as i64)
            } else {
                self.logger.log_event(format!(
                    "El comando SCARD fue ejecutado con la clave: {} pero no se encontraron elementos",
                    key
                ));
                ValorRESP::Null
            }
        } else {
            ValorRESP::SimpleError("ERR".to_string(), "syntax error".to_string())
        }
    }

    /* Comandos para pub sub */

    fn procesar_subscribe(
        &mut self,
        items: &[ValorRESP],
        stream: Arc<Mutex<dyn ReadWrite>>,
        id_cliente: &str,
    ) -> ValorRESP {
        let canales: Option<Vec<String>> = items
            .iter()
            .skip(1)
            .map(|item| {
                if let ValorRESP::BulkString(nombre_canal) = item {
                    Some(nombre_canal.to_string())
                } else {
                    None
                }
            })
            .collect();

        if let Some(canales_a_suscribirse) = canales {
            if canales_a_suscribirse.is_empty() {
                return ValorRESP::SimpleError(
                    "ERR".to_string(),
                    "no channels provided for 'subscribe' command".to_string(),
                );
            }

            let respuestas =
                self.pubsub_broker
                    .agregar_suscriptor(id_cliente, stream, &canales_a_suscribirse);

            if !respuestas.is_empty() {
                let respuestas_formateadas = respuestas
                    .into_iter()
                    .map(|(canal_suscripto, suscripciones_totales)| {
                        ValorRESP::Array(vec![
                            ValorRESP::BulkString("subscribe".to_string()),
                            ValorRESP::BulkString(canal_suscripto),
                            ValorRESP::Integer(suscripciones_totales as i64),
                        ])
                    })
                    .collect();
                self.logger.log_event(format!(
                    "El comando SUBSCRIBE fue ejecutado con los canales: {:?} y el cliente: {}",
                    canales_a_suscribirse, id_cliente
                ));
                return ValorRESP::Array(respuestas_formateadas);
            } else {
                return ValorRESP::Null;
            }
        }

        ValorRESP::SimpleError(
            "ERR".to_string(),
            "invalid arguments for 'subscribe' command".to_string(),
        )
    }

    fn procesar_unsubscribe(&mut self, items: &[ValorRESP], id_cliente: &str) -> ValorRESP {
        let canales: Option<Vec<String>> = items
            .iter()
            .skip(1)
            .map(|item| {
                if let ValorRESP::BulkString(nombre_canal) = item {
                    Some(nombre_canal.to_string())
                } else {
                    None
                }
            })
            .collect();

        if let Some(canales_a_desuscribirse) = canales {
            let respuestas = self
                .pubsub_broker
                .remover_suscriptor(id_cliente, &canales_a_desuscribirse);

            if !respuestas.is_empty() {
                let respuestas_formateadas = respuestas
                    .into_iter()
                    .map(|(canal_desuscripto, suscripciones_totales)| {
                        ValorRESP::Array(vec![
                            ValorRESP::BulkString("unsubscribe".to_string()),
                            ValorRESP::BulkString(canal_desuscripto),
                            ValorRESP::Integer(suscripciones_totales as i64),
                        ])
                    })
                    .collect();
                self.logger.log_event(format!(
                    "El comando UNSUBSCRIBE fue ejecutado con los canales: {:?} y el cliente: {}",
                    canales_a_desuscribirse, id_cliente
                ));
                return ValorRESP::Array(respuestas_formateadas);
            } else {
                return ValorRESP::Null;
            }
        }

        ValorRESP::SimpleError(
            "ERR".to_string(),
            "invalid arguments for 'unsubscribe' command".to_string(),
        )
    }

    fn procesar_publish(&mut self, items: &[ValorRESP]) -> ValorRESP {
        if items.len() != 3 {
            return ValorRESP::SimpleError(
                "ERR".to_string(),
                "wrong number of arguments for 'publish' command".to_string(),
            );
        }

        if let (Some(ValorRESP::BulkString(nombre_canal)), Some(ValorRESP::BulkString(mensaje))) =
            (items.get(1), items.get(2))
        {
            let valores_resp_mensaje: ValorRESP = ValorRESP::Array(vec![
                ValorRESP::BulkString("message".to_string()),
                ValorRESP::BulkString(nombre_canal.to_string()),
                ValorRESP::BulkString(mensaje.to_string()),
            ]);
            let mensaje_resp: String = ConstructorRESP::valor_resp_a_string(&valores_resp_mensaje);

            let cantidad_receptores = self.pubsub_broker.publicar_mensaje(
                nombre_canal,
                &mensaje_resp,
                self.crypto_ctx.clone(),
            );

            let info = match self.info.lock() {
                Ok(guard) => guard,
                Err(poisoned) => {
                    eprintln!("⚠️ Mutex envenenado al bloquear `info`: {:?}", poisoned);
                    poisoned.into_inner()
                }
            };

            let tabla = match self.tabla_estado.lock() {
                Ok(guard) => guard,
                Err(poisoned) => {
                    eprintln!(
                        "⚠️ Mutex envenenado al bloquear `tabla_estado`: {:?}",
                        poisoned
                    );
                    poisoned.into_inner()
                }
            };
            propagar_publish_a_nodos(&info, &tabla, nombre_canal, mensaje);

            self.logger.log_event(format!(
                "El comando PUBLISH fue ejecutado con el canal: {} y el mensaje: {}",
                nombre_canal, mensaje
            ));
            ValorRESP::Integer(cantidad_receptores)
        } else {
            ValorRESP::SimpleError(
                "ERR".to_string(),
                "invalid arguments for 'publish' command".to_string(),
            )
        }
    }

    fn cargar_usuarios(&self) {
        if !self.cluster_map.es_duenio_de_slot("usuarios") {
            return;
        }

        let nodo_id = self.get_id();
        let base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let full_path = base_path.join(format!("aof/nodo-{}.aof", nodo_id));

        if let Ok(contenido) = fs::read_to_string(&full_path) {
            let mut restante = contenido.as_str();

            while !restante.is_empty() {
                match ConstructorRESP::aislar_siguiente_valor(restante) {
                    Ok((comando_str, resto)) => {
                        if let Ok(ValorRESP::Array(valores)) =
                            ConstructorRESP::string_a_valor_resp(&comando_str)
                        {
                            if valores.len() >= 2 {
                                if let (ValorRESP::BulkString(cmd), ValorRESP::BulkString(clave)) =
                                    (&valores[0], &valores[1])
                                {
                                    if cmd.eq_ignore_ascii_case("SADD") && clave == "usuarios" {
                                        return;
                                    }
                                }
                            }
                        }
                        restante = resto;
                    }
                    Err(_) => break,
                }
            }
        }
        let usuarios = [
            "usuario1:password1",
            "usuario2:password2",
            "usuario3:password3",
            "usuario4:password4",
            "usuario5:password5",
            "usuario6:password6",
        ];

        let mut items: Vec<ValorRESP> = vec![
            ValorRESP::BulkString("SADD".to_string()),
            ValorRESP::BulkString("usuarios".to_string()),
        ];

        items.extend(
            usuarios
                .iter()
                .map(|u| ValorRESP::BulkString(u.to_string())),
        );

        let comando = ConstructorRESP::crear_array(&items);

        match OpenOptions::new()
            .append(true)
            .create(true)
            .open(&full_path)
        {
            Ok(mut file) => {
                if let Err(e) = write!(file, "{}", comando) {
                    eprintln!("Error al escribir en AOF ({}): {}", nodo_id, e);
                }
            }
            Err(e) => {
                eprintln!("Error al abrir archivo AOF para nodo {}: {}", nodo_id, e);
            }
        }
    }

    fn guardar_aof(&self, items: &[ValorRESP]) {
        let comando = ConstructorRESP::crear_array(items);

        let base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let (id, soy_master) = match self.info.lock() {
            Ok(info) => (info.id.to_string(), info.es_master()),
            Err(poisoned) => {
                eprintln!("⚠️ Mutex envenenado al bloquear `info`: {:?} ", poisoned);
                let inner = poisoned.into_inner();
                (inner.id.to_string(), inner.es_master())
            }
        };

        self.logger
            .log_event("Comienza el guardado de los comandos en AOF".to_string());

        if soy_master {
            let nodos_a_escribir: Vec<String> = self.cluster_map.obtener_nodos_caidos_shard(&id);

            for nodo_id in nodos_a_escribir {
                let full_path = base_path.join(format!("aof/nodo-{}.aof", nodo_id));

                let archivo = OpenOptions::new().append(true).create(true).open(full_path);
                match archivo {
                    Ok(mut file) => {
                        if let Err(e) = write!(file, "{}", comando) {
                            eprintln!("Error al escribir en AOF: {}", e);
                        }
                        self.logger
                            .log_event(format!("Comando guardado en AOF: {}", comando));
                    }
                    Err(e) => {
                        eprintln!("Error al abrir AOF: {}", e);
                    }
                }
            }
        } else {
            let full_path = base_path.join(format!("aof/nodo-{}.aof", id));

            let archivo = OpenOptions::new().append(true).create(true).open(full_path);
            match archivo {
                Ok(mut file) => {
                    if let Err(e) = write!(file, "{}", comando) {
                        eprintln!("Error al escribir en AOF (slave): {}", e);
                    }
                    self.logger
                        .log_event(format!("(Slave) Comando guardado en su AOF: {}", comando));
                }
                Err(e) => {
                    eprintln!("Error al abrir AOF (slave): {}", e);
                }
            }
        }

        self.logger
            .log_event("Termino de guardar comando en AOF".to_string());
    }

    fn cargar_aof(&mut self, logger: &Arc<Logger>) {
        let base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let id = match self.info.lock() {
            Ok(info) => info.id.to_string(),
            Err(poisoned) => {
                eprintln!(
                    "⚠️ Mutex envenenado al obtener `id` de info: {:?}",
                    poisoned
                );
                let inner = poisoned.into_inner();
                inner.id.to_string()
            }
        };
        let full_path = base_path.join(format!("aof/nodo-{}.aof", id));

        if !full_path.exists() {
            println!("AOF aun no existe");
            logger.log_event("AOF aun no existe".to_string());
            return;
        }

        match fs::read_to_string(full_path) {
            Ok(contenido) => {
                let mut restante = contenido.as_str();
                while !restante.is_empty() {
                    match ConstructorRESP::aislar_siguiente_valor(restante) {
                        Ok((comando_str, resto)) => {
                            match ConstructorRESP::string_a_valor_resp(&comando_str) {
                                Ok(valor) => {
                                    if let ValorRESP::Array(_) = valor {
                                        self.procesar_mensaje_aof(valor);
                                    } else {
                                        eprintln!("Comando en AOF no es Array RESP: {:?}", valor);
                                    }
                                }
                                Err(err) => {
                                    eprintln!("Error parseando valor RESP: {:?}", err);
                                }
                            }

                            restante = resto;
                        }
                        Err(err) => {
                            eprintln!("Error leyendo comando RESP en AOF: {:?}", err);
                            break;
                        }
                    }
                }
                println!("AOF cargado correctamente");
                logger.log_event("AOF cargado correctamente".to_string());
            }
            Err(e) => {
                eprintln!("No se pudo leer el archivo AOF: {}", e);
            }
        }
    }
}
