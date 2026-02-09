use super::gestor_documentos::GestorDocumentos;

use shared::{
    aes::{CRYPTO_KEY, CryptoCtx, PREFIX_LEN_BYTES},
    cluster_map::{ClusterMap, RUTA_CONFIG_CLUSTER},
    documentos::{Documento, DocumentoCalculo, DocumentoTexto, TipoDoc, obtener_tipo_de_doc},
    eventos::{
        CambioEstadoDoc, CrearDoc, EditarDocCalculo, EditarDocTexto, EstadoCatalogoDocs,
        EventoLogin, LoginFail, LoginOk, NuevoUsuarioEditando, UsuarioConectadoDoc,
        UsuarioDesconectadoDoc, UsuarioEditandoAbandona, ValidarCredenciales, obtener_tipo_evento,
    },
    protocolo_resp::{ConstructorRESP, ValorRESP},
};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

const KEY_CATALOGO_DOCS: &str = "catalogo-docs";
const KEY_USUARIOS: &str = "usuarios";

type Conexiones = Arc<Mutex<HashMap<String, Arc<Mutex<TcpStream>>>>>;
type Suscripciones = Arc<Mutex<HashMap<String, Option<String>>>>;
type GestorHandle = Arc<Mutex<GestorDocumentos>>;
type BoolFlag = Arc<Mutex<bool>>;
type ClusterHandle = Arc<Mutex<ClusterMap>>;

//Para evitar problemas con el largo del clippy
pub struct Contexto {
    pub conexiones: Conexiones,
    pub suscripciones_canales: Suscripciones,
    pub gestor_documentos: GestorHandle,
    pub tiene_catalogo_docs: BoolFlag,
    pub cluster_map: ClusterHandle,
    pub crypto: Arc<CryptoCtx>,
}

pub struct ServicioControlPersistencia {
    nodos: Vec<String>,
    conexiones: Conexiones,
    suscripciones_canales: Suscripciones,
    gestor_documentos: GestorHandle,
    tiene_catalogo_docs: BoolFlag,
    cluster_map: ClusterHandle,
    crypto_ctx: Arc<CryptoCtx>,
}

impl ServicioControlPersistencia {
    pub fn new() -> Self {
        let mut cluster_map: ClusterMap = ClusterMap::new("none".to_string());
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG_CLUSTER);
        let direcciones_nodos: Vec<String> = cluster_map.obtener_direcciones_nodos();
        let mut suscripciones_canales = HashMap::new();
        suscripciones_canales.insert(KEY_USUARIOS.to_string(), None);

        ServicioControlPersistencia {
            nodos: direcciones_nodos,
            conexiones: Arc::new(Mutex::new(HashMap::new())),
            suscripciones_canales: Arc::new(Mutex::new(suscripciones_canales)),
            gestor_documentos: Arc::new(Mutex::new(GestorDocumentos::new())),
            tiene_catalogo_docs: Arc::new(Mutex::new(false)),
            cluster_map: Arc::new(Mutex::new(cluster_map)),
            crypto_ctx: Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        }
    }

    /// Entry point del microservicio. Inicia el hilo encargado de recibir los mensajes del channel
    /// por lo cual se le enviaran mensajes a los nodos. Loopea cada un intervalo de tiempo para chequear las conexiones
    /// con todos los nodos y asegurarse que los canales suscriptos del pubsub no se queden sin un nodo que maneje
    /// la suscripcion. Tambien carga el catalogo inicial de documentos.
    pub fn iniciar(&self) {
        let (emisor_mensajes_nodo, receptor_mensajes_nodo) = channel::<ValorRESP>();
        let conexiones_nodos = Arc::clone(&self.conexiones);
        let cluster_map = Arc::clone(&self.cluster_map);
        let crypto = Arc::clone(&self.crypto_ctx);
        thread::spawn(move || {
            ServicioControlPersistencia::manejar_envio_mensaje_nodo(
                receptor_mensajes_nodo,
                conexiones_nodos,
                &cluster_map,
                crypto,
            );
        });

        loop {
            self.checkear_conexion_nodos(&emisor_mensajes_nodo);
            self.consultar_catalogo_docs(&emisor_mensajes_nodo);
            self.asegurar_suscripciones_a_canales(&emisor_mensajes_nodo);
            thread::sleep(Duration::from_secs(5));
        }
    }

    /// Chequea periodicamente las conexiones con los nodos. Si ya esta conectado a un nodo no realiza ninguna logica.
    /// En caso de no estar conectado, intenta conectarse a cada nodo para luego delegar a un hilo el manejo
    /// de mensajes entrantes de ese nodo con `manejar_conexion_nodo`
    fn checkear_conexion_nodos(&self, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        for nodo in &self.nodos {
            let nodo: String = nodo.to_string();
            let esta_conectado_al_nodo: bool = {
                let conexiones = match self.conexiones.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                conexiones.contains_key(&nodo)
            };

            if esta_conectado_al_nodo {
                continue;
            }

            match TcpStream::connect(&nodo) {
                Ok(stream_read) => {
                    println!("✅ Conectado a {}", nodo);

                    let stream_write = stream_read.try_clone().unwrap();

                    {
                        let mut conexiones = match self.conexiones.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        let mut cluster_map = match self.cluster_map.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        conexiones.insert(nodo.to_string(), Arc::new(Mutex::new(stream_write)));
                        cluster_map.actualizar_estado_nodo(nodo.to_string(), true);
                    }

                    let conexiones_clon = Arc::clone(&self.conexiones);
                    let cluster_map_clon = Arc::clone(&self.cluster_map);
                    let suscripciones_canales_clon = Arc::clone(&self.suscripciones_canales);
                    let gestor_documentos_clon = Arc::clone(&self.gestor_documentos);
                    let emisor_mensajes_nodo = emisor_mensajes_nodo.clone();
                    let tiene_catalogo_docs = Arc::clone(&self.tiene_catalogo_docs);
                    let crypto = Arc::clone(&self.crypto_ctx);
                    let contexto = Contexto {
                        conexiones: conexiones_clon,
                        suscripciones_canales: suscripciones_canales_clon,
                        gestor_documentos: gestor_documentos_clon,
                        tiene_catalogo_docs,
                        cluster_map: cluster_map_clon,
                        crypto,
                    };

                    thread::spawn(move || {
                        ServicioControlPersistencia::manejar_conexion_nodo(
                            &nodo,
                            stream_read,
                            emisor_mensajes_nodo,
                            contexto,
                        );
                    });
                }
                Err(e) => {
                    println!("❌ Falló conexión a {}: {}", nodo, e);
                }
            }
        }
    }

    /// Consulta el catalogo de documentos. El catalogo se almacena como un set en los nodos por lo tanto el comando
    /// a usar es "SMEMBERS". Si el catalogo ya fue consultado no es necesario volver a hacerlo dado que
    /// la creacion de nuevos documentos y listarlos se manejan directamente en memoria con el `gestor_documentos` como si fuera
    /// una cache.
    fn consultar_catalogo_docs(&self, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        let debe_consultar_catalogo: bool = {
            let tiene_catalogo_docs_guard = match self.tiene_catalogo_docs.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            !*tiene_catalogo_docs_guard
        };

        if debe_consultar_catalogo {
            let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
                ValorRESP::BulkString("SMEMBERS".to_string()),
                ValorRESP::BulkString(KEY_CATALOGO_DOCS.to_string()),
            ]);
            let _ = emisor_mensajes_nodo.send(mensaje_resp);
        }
    }

    /// Asegura que cada canal suscripto sea manejado por un nodo. Al perder la comunicacion con un nodo que
    /// manejaba la suscripcion a un canal, es necesario volver a conectarse a un nodo para poder recibir
    /// los mensajes publicados en ese canal.
    fn asegurar_suscripciones_a_canales(&self, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        // canales que quedaron sin suscripcion al pubsub
        let canales_a_suscribir: Vec<String> = {
            let suscripciones_canales_guard = match self.suscripciones_canales.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            println!("CANALES: {:?}", suscripciones_canales_guard);

            suscripciones_canales_guard
                .iter()
                .filter_map(|(canal, nodo)| {
                    if nodo.is_none() {
                        Some(canal.to_string())
                    } else {
                        None
                    }
                })
                .collect()
        };

        if !canales_a_suscribir.is_empty() {
            println!(
                "Suscribiendo a canales que quedaron sin suscripción: {:?}",
                canales_a_suscribir
            );
            Self::suscribirse_a_canales_docs(canales_a_suscribir, emisor_mensajes_nodo);
        }
    }

    /// Funcion principal encargada de leer los mensajes recibidos de un nodo. En caso de perder la conexion
    /// debido a un error, se llama a `eliminar_conexion`.
    fn manejar_conexion_nodo(
        nodo: &String,
        mut stream_read: TcpStream,
        emisor_mensajes_nodo: Sender<ValorRESP>,
        contexto: Contexto,
    ) {
        let mut buffer = Vec::new();
        let mut read_buf = [0u8; 4096];
        let mut acumulador_mensaje_resp = String::new();

        loop {
            match stream_read.read(&mut read_buf) {
                Ok(0) => {
                    println!("❌ Conexión cerrada por {}", nodo);
                    break;
                }
                Ok(n) => {
                    buffer.extend_from_slice(&read_buf[..n]);
                    while buffer.len() >= PREFIX_LEN_BYTES {
                        let len_bytes = &buffer[..PREFIX_LEN_BYTES];
                        let msg_len = u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;

                        if buffer.len() < PREFIX_LEN_BYTES + msg_len {
                            break;
                        }

                        let encrypted_msg =
                            buffer[PREFIX_LEN_BYTES..PREFIX_LEN_BYTES + msg_len].to_vec();

                        match contexto.crypto.decrypt(&encrypted_msg) {
                            Ok(decrypted_bytes) => {
                                if let Ok(cadena_resp) = String::from_utf8(decrypted_bytes) {
                                    acumulador_mensaje_resp.push_str(&cadena_resp);

                                    while let Ok((valor, consumidos)) =
                                        ConstructorRESP::parsear_fragmentado(
                                            &acumulador_mensaje_resp,
                                        )
                                    {
                                        acumulador_mensaje_resp.drain(..consumidos);
                                        if let ValorRESP::Array(items) = valor {
                                            let suscripciones_canales =
                                                &contexto.suscripciones_canales;
                                            Self::manejar_tipo_de_respuesta(
                                                &items,
                                                nodo,
                                                suscripciones_canales,
                                                &contexto.gestor_documentos,
                                                &emisor_mensajes_nodo,
                                                &contexto.tiene_catalogo_docs,
                                                &contexto.cluster_map,
                                            );
                                        } else {
                                            println!(
                                                "Descartando otro tipo de respuesta: {:?}",
                                                valor
                                            );
                                        }
                                    }
                                } else {
                                    println!("❌ Error UTF-8 al parsear mensaje desencriptado");
                                }
                            }
                            Err(e) => {
                                println!("❌ Error al desencriptar mensaje: {}", e);
                                break;
                            }
                        }

                        buffer.drain(..PREFIX_LEN_BYTES + msg_len);
                    }
                }
                Err(e) => {
                    println!("❌ Error al leer desde {}: {}", nodo, e);
                    break;
                }
            }
        }

        println!("❌ Cerrando conexión y limpiando estado de nodo {}", nodo);
        let suscripciones_canales = &contexto.suscripciones_canales;
        Self::eliminar_conexion(&contexto.conexiones, nodo, suscripciones_canales);
        let mut cluster_map = match contexto.cluster_map.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        cluster_map.actualizar_estado_nodo(nodo.to_string(), false);
    }

    /// Elimina un nodo de `conexiones`. Luego por cada suscripcion de canal que era manejada por ese nodo, se procede
    /// a marcar como `None` el nodo que la maneja.
    fn eliminar_conexion(
        conexiones: &Conexiones,
        nodo: &str,
        suscripciones_canales: &Arc<Mutex<HashMap<String, Option<String>>>>,
    ) {
        {
            match conexiones.lock() {
                Ok(mut conexiones) => {
                    conexiones.remove(nodo);
                }
                Err(poisoned) => {
                    poisoned.into_inner().remove(nodo);
                }
            }
        }

        let mut suscripciones_canales_guard = match suscripciones_canales.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        for (_canal, nodo_manejador_de_suscripcion) in suscripciones_canales_guard.iter_mut() {
            if let Some(nodo_manejador) = nodo_manejador_de_suscripcion {
                if nodo_manejador == nodo {
                    *nodo_manejador_de_suscripcion = None;
                }
            }
        }
    }

    /// Maneja el tipo de respuesta que envia un nodo. Siguiendo el protocolo RESP, cada respuesta posible tiene una estructura
    /// diferente manejando de forma separada las confirmaciones de `UNSUBSCRIBE`/`SUBSCRIBE`, mensajes entrantes en un canal,
    /// y respuestas de recuperacion de claves (`GET`/`SMEMBERS`)
    fn manejar_tipo_de_respuesta(
        items: &[ValorRESP],
        nodo: &String,
        suscripciones_canales: &Arc<Mutex<HashMap<String, Option<String>>>>,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
        tiene_catalogo_docs: &Arc<Mutex<bool>>,
        cluster_map: &Arc<Mutex<ClusterMap>>,
    ) {
        let primer_elemento: Option<&ValorRESP> = items.first();
        if let Some(valor) = primer_elemento {
            match valor {
                ValorRESP::Array(_) => {
                    Self::manejar_respuesta_suscripciones(items, nodo, suscripciones_canales)
                }
                ValorRESP::BulkString(primer_valor_bulk_string) => {
                    if primer_valor_bulk_string == "message" && items.len() == 3 {
                        // en este caso recibimos un array de bulk strings de un message en un canal
                        Self::manejar_respuesta_mensaje_canal(
                            items,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        );
                    } else if items.len() == 2 || items.len() == 3 {
                        // en este caso seria la respuesta de una clave solicitada
                        Self::manejar_respuesta_clave(
                            items,
                            gestor_documentos,
                            tiene_catalogo_docs,
                            emisor_mensajes_nodo,
                        )
                    } else if items.len() == 6 {
                        // en este caso recibimos un moved
                        Self::manejar_moved(items, emisor_mensajes_nodo, cluster_map);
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

    /// Maneja la confirmacion a un `SUBSCRIBE` o `UNSUBSCRIBE`. En caso de confirmar una suscripcion, se agrega el canal
    /// (o se actualiza en caso de `None`) en `suscripciones_canales`, indicando el nuevo nodo encargado
    /// de manejar la suscripcion al canal. En caso de una desuscripcion, se elimina el canal de `suscripciones_canales`.
    fn manejar_respuesta_suscripciones(
        respuesta_sub: &[ValorRESP],
        nodo: &String,
        suscripciones_canales: &Arc<Mutex<HashMap<String, Option<String>>>>,
    ) {
        // por cada respuesta en respuesta_sub tenemos [subscribe <canal> <numero>]
        // o lo mismo para el unsub
        for respuesta in respuesta_sub {
            if let ValorRESP::Array(elementos) = respuesta {
                match &elementos[..] {
                    [
                        ValorRESP::BulkString(prefijo_mensaje),
                        ValorRESP::BulkString(nombre_canal),
                        ValorRESP::Integer(_),
                    ] => match prefijo_mensaje.as_str() {
                        "subscribe" => {
                            println!(
                                "Confirmacion de suscripcion al canal {} recibida",
                                nombre_canal
                            );
                            if let Ok(mut suscripciones) = suscripciones_canales.lock() {
                                suscripciones
                                    .entry(nombre_canal.to_string())
                                    .and_modify(|valor| *valor = Some(nodo.to_string()))
                                    .or_insert(Some(nodo.to_string()));
                            } else {
                                println!("Error al obtener lock de suscripciones_canales");
                            }
                        }
                        "unsubscribe" => {
                            println!(
                                "Confirmacion de desuscripcion al canal {} recibida",
                                nombre_canal
                            );
                            if let Ok(mut suscripciones) = suscripciones_canales.lock() {
                                suscripciones.remove(nombre_canal);
                            }
                        }
                        _ => {
                            println!(
                                "❌ Comando desconocido en respuesta SUB: {}",
                                prefijo_mensaje
                            );
                        }
                    },
                    _ => {
                        println!("❌ Respuesta SUB inválida: {:?}", respuesta_sub);
                    }
                }
            }
        }
    }

    /// Maneja un mensaje entrante que fue publicado en un canal mediante
    /// el comando `PUBLISH`. El microservicio reacciona a cada evento segun su tipo.
    fn manejar_respuesta_mensaje_canal(
        respuesta_mensaje_canal: &[ValorRESP],
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        match respuesta_mensaje_canal {
            [
                ValorRESP::BulkString(_),
                ValorRESP::BulkString(nombre_canal),
                ValorRESP::BulkString(mensaje_canal),
            ] => {
                // reaccionamos al mensaje publicado en un canal
                if let Some(tipo_evento) = obtener_tipo_evento(mensaje_canal) {
                    match tipo_evento {
                        "EDIT_TEXT" => Self::manejar_edicion_doc_texto(
                            mensaje_canal,
                            nombre_canal,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        ),
                        "EDIT_CELL" => Self::manejar_edicion_doc_calculo(
                            mensaje_canal,
                            nombre_canal,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        ),
                        "CONNECT_DOC" => Self::manejar_conexion_de_usuario_a_doc(
                            mensaje_canal,
                            nombre_canal,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        ),
                        "DISCONNECT_DOC" => Self::manejar_desconexion_de_usuario_a_doc(
                            mensaje_canal,
                            nombre_canal,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        ),
                        "CREATE_DOC" => Self::manejar_creacion_de_doc(
                            mensaje_canal,
                            nombre_canal,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        ),
                        "LOGIN" => Self::manejar_login(
                            mensaje_canal,
                            nombre_canal,
                            gestor_documentos,
                            emisor_mensajes_nodo,
                        ),
                        "VALIDATE_CREDENTIALS" => Self::manejar_validacion_credenciales(
                            mensaje_canal,
                            nombre_canal,
                            emisor_mensajes_nodo,
                        ),
                        "DOC_STATE_CHANGE" | "DOC_LIST" | "NEW_USER_JOIN" | "USER_LEAVE" => {
                            println!("Descartando evento propio del servicio: {}", tipo_evento);
                        }
                        _ => println!("ERROR: tipo de evento recibido invalido: {}", tipo_evento),
                    }
                } else {
                    println!("ERROR: el mensaje publicado no tiene el tipo de evento");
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

    /// Maneja la edicion de un documento de texto. Se encarga de llamar al `gestor_documentos` para modificar
    /// el documento. Luego se encarga de publicar el nuevo estado por el canal del documento y persistirlo en un nodo.
    fn manejar_edicion_doc_texto(
        evento: &str,
        nombre_canal_documento: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if let Some(data_evento) = EditarDocTexto::deserializar(evento) {
            let mut gestor_documentos_guard = match gestor_documentos.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            for (linea, contenido) in data_evento.ediciones {
                gestor_documentos_guard.modificar_documento_texto(
                    nombre_canal_documento,
                    linea,
                    contenido,
                );
            }
            if let Some(Documento::Texto(documento_texto)) =
                gestor_documentos_guard.obtener_documento(nombre_canal_documento)
            {
                Self::enviar_cambio_estado_documento_por_canal(
                    documento_texto.serializar(),
                    nombre_canal_documento,
                    emisor_mensajes_nodo,
                );
                Self::enviar_set_documento(
                    documento_texto.serializar(),
                    nombre_canal_documento.to_string(),
                    emisor_mensajes_nodo,
                );
            }
        } else {
            println!("ERROR: no se pudo deserializar el evento de edicion de documento texto");
        }
    }

    /// Maneja la edicion de un documento de calculo. Se encarga de llamar al `gestor_documentos` para modificar
    /// el documento. Luego se encarga de publicar el nuevo estado por el canal del documento y persistirlo en un nodo.
    fn manejar_edicion_doc_calculo(
        evento: &str,
        nombre_canal_documento: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if let Some(data_evento) = EditarDocCalculo::deserializar(evento) {
            let mut gestor_documentos_guard = match gestor_documentos.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            for (fila, columna, contenido) in data_evento.ediciones {
                gestor_documentos_guard.modificar_celda_documento_calculo(
                    nombre_canal_documento,
                    fila,
                    columna,
                    contenido,
                );
            }
            if let Some(Documento::Calculo(documento_calculo)) =
                gestor_documentos_guard.obtener_documento(nombre_canal_documento)
            {
                Self::enviar_cambio_estado_documento_por_canal(
                    documento_calculo.serializar(),
                    nombre_canal_documento,
                    emisor_mensajes_nodo,
                );
                Self::enviar_set_documento(
                    documento_calculo.serializar(),
                    nombre_canal_documento.to_string(),
                    emisor_mensajes_nodo,
                );
            }
        } else {
            println!("ERROR: no se pudo deserializar el evento de edicion de documento calculo");
        }
    }

    /// Maneja la conexion de un usuario a un documento. Agrega a usuarios editando ese documento al usuario conectado
    /// y luego publica por el canal anunciando la conexion de este usuario al documento. En caso de no poseer el contenido
    /// del documento cargado en `gestor_documentos`, envia un `GET` a un nodo para recuperar por primera vez el contenido.
    fn manejar_conexion_de_usuario_a_doc(
        evento: &str,
        nombre_canal_documento: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if let Some(data_evento) = UsuarioConectadoDoc::deserializar(evento) {
            let mut gestor_documentos_guard = match gestor_documentos.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            gestor_documentos_guard
                .agregar_usuario_editando_documento(&data_evento.usuario, nombre_canal_documento);

            if let Some(documento) =
                gestor_documentos_guard.obtener_documento(nombre_canal_documento)
            {
                match documento {
                    Documento::Calculo(documento_calculo) => {
                        Self::enviar_nuevo_usuario_conectado_por_canal(
                            documento_calculo.serializar(),
                            gestor_documentos_guard
                                .listar_usuarios_editando_documento(nombre_canal_documento),
                            nombre_canal_documento,
                            emisor_mensajes_nodo,
                        );
                    }
                    Documento::Texto(documento_texto) => {
                        Self::enviar_nuevo_usuario_conectado_por_canal(
                            documento_texto.serializar(),
                            gestor_documentos_guard
                                .listar_usuarios_editando_documento(nombre_canal_documento),
                            nombre_canal_documento,
                            emisor_mensajes_nodo,
                        );
                    }
                }
            } else {
                // el documento esta en el listado pero el contenido no fue cargado por primera vez
                println!(
                    "Documento {} no encontrado en memoria. Enviando GET para recuperarlo",
                    nombre_canal_documento
                );
                Self::enviar_get_documento(
                    nombre_canal_documento.to_string(),
                    emisor_mensajes_nodo,
                );
            }
        } else {
            println!("ERROR: no se pudo deserializar el evento de usuario conectado a documento");
        }
    }

    /// Maneja la desconexion de un usuario a un documento. Remueve de usuarios editando ese documento al usuario desconectado
    /// y luego publica por el canal anunciando la desconexion de este usuario al documento.
    fn manejar_desconexion_de_usuario_a_doc(
        evento: &str,
        nombre_canal_documento: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if let Some(data_evento) = UsuarioDesconectadoDoc::deserializar(evento) {
            let mut gestor_documentos_guard = match gestor_documentos.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            gestor_documentos_guard
                .remover_usuario_editando_documento(&data_evento.usuario, nombre_canal_documento);

            Self::enviar_usuario_desconectado_por_canal(
                gestor_documentos_guard.listar_usuarios_editando_documento(nombre_canal_documento),
                nombre_canal_documento,
                emisor_mensajes_nodo,
            );
        } else {
            println!(
                "ERROR: no se pudo deserializar el evento de usuario desconectado a documento"
            );
        }
    }

    /// Maneja la creacion de un documento con un contenido inicial.
    /// Luego procede a enviar un mensaje a un nodo para agregar el documento al
    /// catalogo y envia por el canal del catalogo la nueva lista actualizada. Envia una suscripcion al canal del documento
    /// para comenzar a escuchar los mensajes de un usuario que publique en el.
    fn manejar_creacion_de_doc(
        evento: &str,
        nombre_canal: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if nombre_canal != KEY_CATALOGO_DOCS {
            println!("ERROR: intento de creacion de doc en canal invalido");
            return;
        }

        if let Some(data_evento) = CrearDoc::deserializar(evento) {
            let mut gestor_documentos_guard = match gestor_documentos.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            match data_evento.tipo {
                TipoDoc::Calculo => {
                    gestor_documentos_guard.agregar_documento(
                        &data_evento.documento,
                        Some(Documento::Calculo(DocumentoCalculo::crear_vacio())),
                    );
                }
                TipoDoc::Texto => {
                    gestor_documentos_guard.agregar_documento(
                        &data_evento.documento,
                        Some(Documento::Texto(DocumentoTexto::new(vec!["".to_string()]))),
                    );
                }
            }
            let catalogo_actualizado = gestor_documentos_guard.listar_documentos();
            Self::persistir_doc_en_catalogo(
                nombre_canal,
                &data_evento.documento,
                emisor_mensajes_nodo,
            );
            Self::persistir_documento_creado(
                gestor_documentos_guard.obtener_documento(&data_evento.documento),
                &data_evento.documento,
                emisor_mensajes_nodo,
            );
            Self::enviar_catalogo_docs_por_canal(
                catalogo_actualizado,
                nombre_canal,
                emisor_mensajes_nodo,
            );
            Self::suscribirse_a_canales_docs(vec![data_evento.documento], emisor_mensajes_nodo);
        } else {
            println!("ERROR: no se pudo deserializar el evento de crear documento");
        }
    }

    fn persistir_documento_creado(
        documento_obtenido: Option<&Documento>,
        nombre_documento: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if let Some(documento) = documento_obtenido {
            match documento {
                Documento::Calculo(documento_calculo) => {
                    Self::enviar_set_documento(
                        documento_calculo.serializar(),
                        nombre_documento.to_string(),
                        emisor_mensajes_nodo,
                    );
                }
                Documento::Texto(documento_texto) => {
                    Self::enviar_set_documento(
                        documento_texto.serializar(),
                        nombre_documento.to_string(),
                        emisor_mensajes_nodo,
                    );
                }
            }
        }
    }

    /// Maneja el evento de login publicado por un usuario en el canal del catalogo de documentos. El microservicio reacciona
    /// enviando un evento por el mismo canal, con el estado del catalogo.
    fn manejar_login(
        evento: &str,
        nombre_canal: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if nombre_canal != KEY_CATALOGO_DOCS {
            println!("ERROR: intento de login en canal invalido");
            return;
        }

        if EventoLogin::deserializar(evento).is_some() {
            let gestor_documentos_guard = match gestor_documentos.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            Self::enviar_catalogo_docs_por_canal(
                gestor_documentos_guard.listar_documentos(),
                nombre_canal,
                emisor_mensajes_nodo,
            );
        } else {
            println!("ERROR: no se pudo deserializar el evento de login");
        }
    }

    /// Maneja el evento de validar credenciales del login
    fn manejar_validacion_credenciales(
        evento: &str,
        nombre_canal: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if nombre_canal != KEY_USUARIOS {
            println!("ERROR: intento de validar credenciales en canal invalido");
            return;
        }

        if let Some(data_evento) = ValidarCredenciales::deserializar(evento) {
            let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
                ValorRESP::BulkString("SISMEMBER".to_string()),
                ValorRESP::BulkString(KEY_USUARIOS.to_string()),
                ValorRESP::BulkString(format!(
                    "{}:{}",
                    data_evento.usuario, data_evento.contrasenia
                )),
            ]);
            let _ = emisor_mensajes_nodo.send(mensaje_resp);
        } else {
            println!("ERROR: no se pudo deserializar el evento de validar credenciales");
        }
    }

    /// Maneja la respuesta de una clave. Segun el formato de la respuesta maneja cada caso ya sea
    /// la recuperacion de un String o Set o un valor nulo de clave.
    fn manejar_respuesta_clave(
        respuesta_get: &[ValorRESP],
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        tiene_catalogo_docs: &Arc<Mutex<bool>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        match respuesta_get {
            [ValorRESP::BulkString(clave), ValorRESP::BulkString(valor)] => {
                Self::manejar_respuesta_clave_string(
                    clave,
                    valor,
                    gestor_documentos,
                    emisor_mensajes_nodo,
                );
            }
            [ValorRESP::BulkString(clave), ValorRESP::Array(valores)] => {
                // obtenemos el catalogo de docs, este caso responde al SMEMBERS
                Self::manejar_respuesta_clave_set(
                    clave,
                    valores,
                    gestor_documentos,
                    tiene_catalogo_docs,
                    emisor_mensajes_nodo,
                );
            }
            [
                ValorRESP::BulkString(clave),
                ValorRESP::BulkString(miembro),
                ValorRESP::Integer(es_miembro),
            ] => {
                // verificamos si un usuario existe en el set, este caso responde al SISMEMBER
                Self::manejar_respuesta_clave_set_is_member(
                    clave,
                    miembro,
                    *es_miembro != 0,
                    emisor_mensajes_nodo,
                );
            }
            [ValorRESP::BulkString(clave), ValorRESP::Null] => {
                // obtenemos el catalogo de docs vacio
                Self::manejar_respuesta_clave_null(
                    clave,
                    tiene_catalogo_docs,
                    emisor_mensajes_nodo,
                );
            }
            _ => {
                println!(
                    "❌ Respuesta de solicitud de clave inválida: {:?}",
                    respuesta_get
                );
            }
        }
    }

    /// Maneja el caso donde se envia un comando de persistencia a una replica para forzar el moved.
    /// El moved nos va a decir cual es la direccion del nuevo master en caso de haberle enviado a la replica
    /// que no fue promovida.
    fn manejar_moved(
        items: &[ValorRESP],
        emisor_mensajes_nodo: &Sender<ValorRESP>,
        cluster_map: &Arc<Mutex<ClusterMap>>,
    ) {
        match &items {
            [
                ValorRESP::BulkString(prefijo_mensaje),
                ValorRESP::BulkString(direccion),
                ValorRESP::BulkString(_slot),
                ValorRESP::BulkString(comando),
                ValorRESP::BulkString(clave),
                ValorRESP::BulkString(valor),
            ] => {
                if prefijo_mensaje == "MOVED" {
                    let mut cluster_map_guard = match cluster_map.lock() {
                        Ok(guard) => guard,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    println!("Actualizando master con direccion {}", direccion);
                    cluster_map_guard.actualizar_rol_nodo(direccion, "master");

                    if comando == "SADD" {
                        Self::persistir_doc_en_catalogo(clave, valor, emisor_mensajes_nodo);
                    } else {
                        Self::enviar_set_documento(
                            valor.to_string(),
                            clave.to_string(),
                            emisor_mensajes_nodo,
                        );
                    }
                }
            }
            _ => {
                println!("❌ Respuesta MOVED inválida: {:?}", items);
            }
        }
    }

    /// Maneja la respuesta de una clave string. Esta funcion se encarga de agregar un documento a gestor_documentos y
    /// publicar un evento por el canal del documento anunciando que se conecto un nuevo usuario. Este evento se publica
    /// dado que la primera vez que un usuario se conecta a editar un documento, este no se encuentra cargado en `gestor_documentos`
    /// por lo que es necesario publicar el evento que se encargaria la funcion `manejar_conexion_de_usuario_a_doc`.
    fn manejar_respuesta_clave_string(
        clave: &String,
        valor: &String,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let tipo_doc = obtener_tipo_de_doc(valor.to_string());
        println!("Documento {} recibido", clave);
        match tipo_doc {
            Some(TipoDoc::Texto) => {
                let documento = DocumentoTexto::deserializar(valor);
                match documento {
                    Ok(documento_texto) => {
                        let documento_serializado: String = documento_texto.serializar();
                        let mut gestor_documentos_guard = match gestor_documentos.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        gestor_documentos_guard
                            .agregar_documento(clave, Some(Documento::Texto(documento_texto)));
                        Self::enviar_nuevo_usuario_conectado_por_canal(
                            documento_serializado,
                            gestor_documentos_guard.listar_usuarios_editando_documento(clave),
                            clave,
                            emisor_mensajes_nodo,
                        );
                    }
                    Err(err) => {
                        println!("{}", err);
                    }
                }
            }
            Some(TipoDoc::Calculo) => {
                let documento = DocumentoCalculo::deserializar(valor);
                match documento {
                    Ok(documento_calculo) => {
                        let documento_serializado: String = documento_calculo.serializar();
                        let mut gestor_documentos_guard = match gestor_documentos.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        gestor_documentos_guard
                            .agregar_documento(clave, Some(Documento::Calculo(documento_calculo)));
                        Self::enviar_nuevo_usuario_conectado_por_canal(
                            documento_serializado,
                            gestor_documentos_guard.listar_usuarios_editando_documento(clave),
                            clave,
                            emisor_mensajes_nodo,
                        );
                    }
                    Err(err) => {
                        println!("{}", err);
                    }
                }
            }
            None => {}
        }
    }

    /// Maneja la respuesta de un set. El set manejado por el microservicio es el catalogo de documentos.
    /// Almacena los documentos en el gestor de documentos asignandoles como contenido None para evitar precargarlos
    /// de forma innecesaria. Finalmente se suscribe a los canales de estos documentos.
    fn manejar_respuesta_clave_set(
        clave: &String,
        valores: &Vec<ValorRESP>,
        gestor_documentos: &Arc<Mutex<GestorDocumentos>>,
        tiene_catalogo_docs: &Arc<Mutex<bool>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if clave == KEY_CATALOGO_DOCS {
            {
                println!("Catalogo de documentos recibido: {:?}", valores);
                let mut tiene_catalogo_docs_guard = match tiene_catalogo_docs.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                *tiene_catalogo_docs_guard = true;
            }
            let mut canales_a_suscribirse: Vec<String> = vec![];
            {
                let mut gestor_documentos_guard = match gestor_documentos.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                for valor in valores {
                    if let ValorRESP::BulkString(nombre_documento) = valor {
                        gestor_documentos_guard.agregar_documento(nombre_documento, None);
                        canales_a_suscribirse.push(nombre_documento.to_string());
                    }
                }
                // se agrega el canal de catalogo de docs para tambien suscribirse
                canales_a_suscribirse.push(KEY_CATALOGO_DOCS.to_string());
            }
            Self::suscribirse_a_canales_docs(canales_a_suscribirse, emisor_mensajes_nodo);
        }
    }

    fn manejar_respuesta_clave_set_is_member(
        clave: &String,
        miembro: &String,
        es_miembro: bool,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if clave == "usuarios" {
            let evento_serializado: String = if es_miembro {
                let evento_login_ok: LoginOk = LoginOk::new(miembro.to_string());
                evento_login_ok.serializar()
            } else {
                let evento_login_fail: LoginFail = LoginFail::new(miembro.to_string());
                evento_login_fail.serializar()
            };
            let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
                ValorRESP::BulkString("PUBLISH".to_string()),
                ValorRESP::BulkString(KEY_USUARIOS.to_string()),
                ValorRESP::BulkString(evento_serializado),
            ]);
            let _ = emisor_mensajes_nodo.send(mensaje_resp);
        }
    }

    /// Maneja la respuesta de una clave null. Dado los casos de uso, el caso donde recuperar una clave
    /// devuelva null es cuando el catalogo de documentos recuperado no tenia ningun valor previo.
    /// Para el caso de los documentos, siempre son persistidos con un valor inicial por lo que para recuperar un documento
    /// implica haberlo creado antes.
    fn manejar_respuesta_clave_null(
        clave: &String,
        tiene_catalogo_docs: &Arc<Mutex<bool>>,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        if clave == KEY_CATALOGO_DOCS {
            println!("Catalogo de documentos vacío recibido");
            {
                let mut tiene_catalogo_docs_guard = match tiene_catalogo_docs.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                *tiene_catalogo_docs_guard = true;
            }
            Self::suscribirse_a_canales_docs(
                vec![KEY_CATALOGO_DOCS.to_string()],
                emisor_mensajes_nodo,
            );
        }
    }

    // ----- Emisores de channel -----

    fn persistir_doc_en_catalogo(
        nombre_canal_catalogo: &String,
        nombre_documento: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("SADD".to_string()),
            ValorRESP::BulkString(nombre_canal_catalogo.to_string()),
            ValorRESP::BulkString(nombre_documento.to_string()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn enviar_get_documento(nombre_documento: String, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("GET".to_string()),
            ValorRESP::BulkString(nombre_documento.to_string()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn enviar_set_documento(
        documento_serializado: String,
        nombre_documento: String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("SET".to_string()),
            ValorRESP::BulkString(nombre_documento.to_string()),
            ValorRESP::BulkString(documento_serializado),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn enviar_cambio_estado_documento_por_canal(
        documento_serializado: String,
        nombre_documento: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let evento_cambio_estado_doc: CambioEstadoDoc =
            CambioEstadoDoc::new(nombre_documento.to_string(), documento_serializado);
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("PUBLISH".to_string()),
            ValorRESP::BulkString(nombre_documento.to_string()),
            ValorRESP::BulkString(evento_cambio_estado_doc.serializar()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn enviar_nuevo_usuario_conectado_por_canal(
        documento_serializado: String,
        usuarios_editando: Vec<&String>,
        nombre_documento: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let usuarios_editando: Vec<String> =
            usuarios_editando.iter().map(|s| s.to_string()).collect();
        let evento_nuevo_usuario_editando: NuevoUsuarioEditando = NuevoUsuarioEditando::new(
            nombre_documento.to_string(),
            usuarios_editando,
            documento_serializado,
        );
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("PUBLISH".to_string()),
            ValorRESP::BulkString(nombre_documento.to_string()),
            ValorRESP::BulkString(evento_nuevo_usuario_editando.serializar()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn enviar_usuario_desconectado_por_canal(
        usuarios_editando: Vec<&String>,
        nombre_documento: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let usuarios_editando: Vec<String> =
            usuarios_editando.iter().map(|s| s.to_string()).collect();
        let evento_usuario_editando_abandona: UsuarioEditandoAbandona =
            UsuarioEditandoAbandona::new(nombre_documento.to_string(), usuarios_editando);
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("PUBLISH".to_string()),
            ValorRESP::BulkString(nombre_documento.to_string()),
            ValorRESP::BulkString(evento_usuario_editando_abandona.serializar()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn enviar_catalogo_docs_por_canal(
        catalogo_docs: Vec<&String>,
        nombre_canal: &String,
        emisor_mensajes_nodo: &Sender<ValorRESP>,
    ) {
        let catalogo_docs: Vec<String> = catalogo_docs.iter().map(|s| s.to_string()).collect();
        let evento_estado_catalogo_docs: EstadoCatalogoDocs =
            EstadoCatalogoDocs::new(catalogo_docs);
        let mensaje_resp: ValorRESP = ValorRESP::Array(vec![
            ValorRESP::BulkString("PUBLISH".to_string()),
            ValorRESP::BulkString(nombre_canal.to_string()),
            ValorRESP::BulkString(evento_estado_catalogo_docs.serializar()),
        ]);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    fn suscribirse_a_canales_docs(canales: Vec<String>, emisor_mensajes_nodo: &Sender<ValorRESP>) {
        let mut valores_resp: Vec<ValorRESP> = vec![ValorRESP::BulkString("SUBSCRIBE".to_string())];
        for canal in canales {
            valores_resp.push(ValorRESP::BulkString(canal));
        }
        let mensaje_resp: ValorRESP = ValorRESP::Array(valores_resp);
        let _ = emisor_mensajes_nodo.send(mensaje_resp);
    }

    // ----- Receptor de channel -----

    /// Recibe los mensajes emitidos por el channel, enviando al nodo correspondiente un mensaje
    fn manejar_envio_mensaje_nodo(
        receptor_mensajes_nodo: Receiver<ValorRESP>,
        conexiones: Arc<Mutex<HashMap<String, Arc<Mutex<TcpStream>>>>>,
        cluster_map: &Arc<Mutex<ClusterMap>>,
        crypto: Arc<CryptoCtx>,
    ) {
        while let Ok(mensaje_resp) = receptor_mensajes_nodo.recv() {
            if let ValorRESP::Array(valores_mensaje) = &mensaje_resp {
                let nodo_destino: Option<String> =
                    Self::obtener_nodo_destino(valores_mensaje, cluster_map);
                let mensaje: String = ConstructorRESP::valor_resp_a_string(&mensaje_resp);

                if let Some(direccion) = nodo_destino {
                    println!("Mensaje a enviar a nodo {direccion}: {mensaje}");

                    let conexiones_guard = match conexiones.lock() {
                        Ok(guard) => guard,
                        Err(poisoned) => poisoned.into_inner(),
                    };

                    if let Some(stream_nodo_arc) = conexiones_guard.get(&direccion) {
                        let mut stream_nodo = match stream_nodo_arc.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        let datos_encriptados = crypto.encrypt_and_prefix_len(mensaje.as_bytes());

                        if let Err(error) = stream_nodo.write_all(&datos_encriptados) {
                            println!(
                                "❌ Error al enviar el comando: {}\n al nodo: {}",
                                error, direccion
                            );
                        }
                    }
                } else {
                    println!(
                        "❌ No se encontró direccion de nodo destino para mensaje {:?}",
                        mensaje_resp
                    );
                }
            }
        }
    }

    /// Obtiene el nodo a enviar el mensaje. Dependiendo del tipo de operacion es necesario obtener un nodo distinto
    /// En el caso de una persistencia, el nodo master
    /// En el caso de recuperar el valor de una key, puede ser tanto el master como sus replicas
    /// En el caso del pubsub, al no ser sharded, cualquier nodo del cluster puede recibir el comando. Esto
    /// es posible ya que no importa el nodo al cual te suscribas a un canal, siempre el publish se broadcastea a todos
    /// los nodos del cluster
    fn obtener_nodo_destino(
        valores_resp: &[ValorRESP],
        cluster_map: &Arc<Mutex<ClusterMap>>,
    ) -> Option<String> {
        if let ValorRESP::BulkString(comando) = &valores_resp[0] {
            let cluster_map_guard = match cluster_map.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            match comando.as_str() {
                "PUBLISH" | "SUBSCRIBE" => cluster_map_guard.obtener_nodo_aleatorio_del_cluster(),
                "GET" | "SMEMBERS" | "SISMEMBER" => {
                    if valores_resp.len() > 1 {
                        if let ValorRESP::BulkString(clave) = &valores_resp[1] {
                            return cluster_map_guard.obtener_duenio_de_slot_lectura(clave);
                        }
                        None
                    } else {
                        println!("Error: GET/SMEMBERS no contiene una key");
                        None
                    }
                }
                "SET" | "SADD" => {
                    if valores_resp.len() > 1 {
                        if let ValorRESP::BulkString(clave) = &valores_resp[1] {
                            let nodo_escritura =
                                cluster_map_guard.obtener_duenio_de_slot_escritura(clave);

                            if nodo_escritura.is_some() {
                                return nodo_escritura;
                            }

                            return cluster_map_guard.obtener_duenio_de_slot_lectura(clave);
                        }
                        None
                    } else {
                        println!("Error: SET/SADD no contiene una key");
                        None
                    }
                }
                _ => {
                    println!("Error: comando no soportado por el servicio");
                    None
                }
            }
        } else {
            println!("Error: comando mal formateado");
            None
        }
    }
}
