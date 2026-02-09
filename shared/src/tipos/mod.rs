/// Representa la configuración básica de un nodo del cluster,
/// obtenida desde un archivo JSON de configuración externa.
#[derive(Debug, Clone)]
pub struct ConfigNodo {
    pub puerto: u16,
    pub es_master: bool,
    pub id_master: Option<String>,
}
