use rand::rng;
use rand::seq::IndexedRandom;

use crate::hash_slots as hashSlot;
use std::collections::HashMap;
use std::path::PathBuf;
use std::{env, fs};

use crate::tipos::ConfigNodo;
use crate::utils::parse_ini;

pub const RUTA_CONFIG_CLUSTER: &str = "redis-node/config/redis.conf";

#[derive(Debug, Clone)]
pub struct Rango {
    pub inicio: u16,
    pub fin: u16,
}

#[derive(Debug)]
pub struct InfoNodo {
    pub id: String,
    pub rango: Rango,
    pub rol: String, // "master" o "slave"
    pub activo: bool,
}

#[derive(Default)]

pub struct ClusterMap {
    direccion: String,
    configuracion_nodos: HashMap<String, ConfigNodo>,
    reparticion_slots: HashMap<String, InfoNodo>,
}

impl ClusterMap {
    pub fn new(ip_puerto: String) -> Self {
        ClusterMap {
            reparticion_slots: HashMap::new(),
            direccion: ip_puerto,
            configuracion_nodos: HashMap::new(),
        }
    }

    pub fn obtener_numero_slot(&self, clave: &str) -> u16 {
        hashSlot::calcular_hash_slot(clave)
    }

    /// Devuelve un nodo activo para operaciones de lectura
    pub fn obtener_duenio_de_slot_lectura(&self, clave: &str) -> Option<String> {
        let slot = self.obtener_numero_slot(clave);
        let candidatos: Vec<&String> = self
            .reparticion_slots
            .iter()
            .filter(|(_, info)| info.activo && slot >= info.rango.inicio && slot <= info.rango.fin)
            .map(|(ip, _)| ip)
            .collect();
        if !candidatos.is_empty() {
            let elegido = candidatos.choose(&mut rng()).unwrap();
            return Some((*elegido).clone());
        }
        None
    }

    pub fn obtener_rango_por_id(&self, id: &str) -> Option<(u16, u16)> {
        self.reparticion_slots
            .values()
            .find(|info| info.id == id)
            .map(|info| (info.rango.inicio, info.rango.fin))
    }

    pub fn obtener_nodos_caidos_shard(&self, node_id: &str) -> Vec<String> {
        let (inicio, fin) = match self.obtener_rango_por_id(node_id) {
            Some(info) => info,
            None => return Vec::new(),
        };

        let mut arr: Vec<String> = self
            .reparticion_slots
            .iter()
            .filter(|(_id, info)| {
                info.rango.inicio == inicio && info.rango.fin == fin && !info.activo
            })
            .map(|(_ip, info)| info.id.to_string())
            .collect();

        arr.push(node_id.to_string());
        arr
    }

    pub fn obtener_id_replicas_de_slot(&self, clave: &str) -> Vec<&String> {
        let slot = self.obtener_numero_slot(clave);
        let replicas: Vec<&String> = self
            .reparticion_slots
            .iter()
            .filter(|(_, info)| {
                info.activo
                    && slot >= info.rango.inicio
                    && slot <= info.rango.fin
                    && info.rol == "slave"
            })
            .map(|(_, info)| &info.id)
            .collect();
        replicas
    }

    /// Devuelve el nodo activo master para operaciones de escritura
    pub fn obtener_duenio_de_slot_escritura(&self, clave: &str) -> Option<String> {
        let slot = self.obtener_numero_slot(clave);
        for (ip, info) in &self.reparticion_slots {
            if info.activo
                && info.rol == "master"
                && slot >= info.rango.inicio
                && slot <= info.rango.fin
            {
                return Some(ip.clone());
            }
        }
        None
    }

    pub fn obtener_slots_asociados_a_nodo(&self, ip: &str) -> Vec<u16> {
        if let Some(info) = self.reparticion_slots.get(ip) {
            if info.activo {
                return (info.rango.inicio..=info.rango.fin).collect();
            }
        }
        Vec::new()
    }

    pub fn es_duenio_de_slot(&self, clave: &str) -> bool {
        let slot = self.obtener_numero_slot(clave);
        if let Some(info) = self.reparticion_slots.get(&self.direccion) {
            return info.activo && slot >= info.rango.inicio && slot <= info.rango.fin;
        }
        false
    }

    pub fn puede_escribir(&self, clave: &str, ip: &str, puerto: u16) -> bool {
        let slot = self.obtener_numero_slot(clave);
        let direccion = format!("{ip}:{puerto}");
        if let Some(info) = self.reparticion_slots.get(&direccion) {
            return info.activo
                && info.rol == "master"
                && slot >= info.rango.inicio
                && slot <= info.rango.fin;
        }
        false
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
        let rango = Rango { inicio, fin };
        let info = InfoNodo {
            rango,
            rol,
            activo,
            id,
        };
        self.reparticion_slots.insert(ip, info);
    }

    pub fn sincronizar_con_tabla_estado(&mut self, estados_nodos: Vec<(String, bool, String)>) {
        for (direccion, activo, rol) in estados_nodos {
            self.actualizar_estado_nodo(direccion.to_string(), activo);
            self.actualizar_rol_nodo(&direccion, &rol);
        }
    }

    pub fn actualizar_estado_nodo(&mut self, ip: String, activo: bool) {
        if let Some(info) = self.reparticion_slots.get_mut(&ip) {
            info.activo = activo;
        } else {
            eprintln!("No se encontró el nodo con IP: {ip}");
        }
    }

    pub fn actualizar_rol_nodo(&mut self, ip: &String, rol: &str) {
        if let Some(info) = self.reparticion_slots.get_mut(ip) {
            info.rol = rol.to_string();
        } else {
            eprintln!("No se encontró el nodo con IP: {ip}");
        }
    }

    pub fn obtener_estado_nodo(&self, ip: &str) -> Option<bool> {
        self.reparticion_slots.get(ip).map(|info| info.activo)
    }

    pub fn set_ip(&mut self, ip: String) {
        self.direccion = ip;
    }

    pub fn cargar_desde_configuracion(&mut self, ruta_config: &str) {
        let mut base_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        base_path.pop();
        let full_path = base_path.join(ruta_config);

        if !full_path.exists() {
            eprintln!("El archivo no existe en la ruta: {full_path:?}");
            return;
        }

        let contents = match fs::read_to_string(&full_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error al leer '{}': {}", full_path.display(), e);
                return;
            }
        };

        let secciones = parse_ini(&contents);

        for mapa in secciones {
            let id = mapa.get("id").cloned().unwrap_or_else(|| "1".into());
            let ip = mapa
                .get("ip")
                .cloned()
                .unwrap_or_else(|| "127.0.0.1".into());
            let puerto = mapa
                .get("port")
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(6379);
            let slots_init = mapa
                .get("slots_init")
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            let slots_end = mapa
                .get("slots_end")
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            let rol = mapa.get("role").cloned().unwrap_or_else(|| "master".into());
            let ip_puerto = format!("{ip}:{puerto}");
            if ip_puerto == self.direccion {
                self.direccion = ip_puerto.clone();
            }
            self.actualizar_cluster_map(id, ip_puerto, slots_init, slots_end, rol, true);
        }
    }

    pub fn obtener_configuracion_del_nodo(&self, id: &str) -> Option<&ConfigNodo> {
        self.configuracion_nodos.get(id)
    }

    pub fn obtener_direcciones_nodos(&self) -> Vec<String> {
        self.reparticion_slots
            .keys()
            .map(|ip| ip.to_string())
            .collect()
    }

    pub fn obtener_nodo_aleatorio_del_cluster(&self) -> Option<String> {
        let candidatos: Vec<&String> = self
            .reparticion_slots
            .iter()
            .filter(|(_, info)| info.activo)
            .map(|(ip, _)| ip)
            .collect();

        if !candidatos.is_empty() {
            let elegido = candidatos.choose(&mut rng()).unwrap();
            return Some((*elegido).clone());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtener_slots_asociados_a_nodo() {
        let mut cluster_map = ClusterMap::new("123".to_string());
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG_CLUSTER);
        assert!(
            !cluster_map.reparticion_slots.is_empty(),
            "El mapa de slots no debería estar vacío"
        );
        let clave = "test_key";
        assert!(
            cluster_map.obtener_duenio_de_slot_lectura(clave).is_some(),
            "Debería haber un dueño para la clave"
        );
        let numero_slot = cluster_map.obtener_numero_slot(clave);
        println!("Clave '{}' -> slot {}", clave, numero_slot);
        println!(
            "Dueño lectura: {:?}",
            cluster_map.obtener_duenio_de_slot_lectura(clave)
        );
    }

    #[test]
    fn obtener_direcciones_de_nodos() {
        let mut cluster_map = ClusterMap::new("123".to_string());
        cluster_map.cargar_desde_configuracion(RUTA_CONFIG_CLUSTER);

        assert_eq!(cluster_map.obtener_direcciones_nodos().len(), 9);
    }
}
