use std::collections::HashMap;
use std::fs;

#[derive(Debug, Clone)]
pub struct NodoConfig {
    pub id: String,
    pub ip: String,
    pub port: u16,
    pub node_port: u16,
    pub slots_init: u16,
    pub slots_end: u16,
    pub role: String,
    pub replica_of: String,
}

pub fn leer_configuracion(path: &str) -> Result<Vec<NodoConfig>, Box<dyn std::error::Error>> {
    let contenido = fs::read_to_string(path)?;
    let mut nodos = Vec::new();
    let mut actual: Option<HashMap<String, String>> = None;

    for linea in contenido.lines() {
        let linea = linea.trim();
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }

        if linea.starts_with('[') && linea.ends_with(']') {
            if let Some(mapa) = actual.take() {
                nodos.push(crear_config_nodo(mapa)?);
            }
            actual = Some(HashMap::new());
        } else if let Some(pos) = linea.find('=') {
            let key = linea[..pos].trim().to_string();
            let value = linea[pos + 1..].trim().to_string();
            if let Some(mapa) = actual.as_mut() {
                mapa.insert(key, value);
            }
        }
    }

    if let Some(mapa) = actual {
        nodos.push(crear_config_nodo(mapa)?);
    }

    Ok(nodos)
}

fn crear_config_nodo(
    mapa: HashMap<String, String>,
) -> Result<NodoConfig, Box<dyn std::error::Error>> {
    Ok(NodoConfig {
        id: mapa.get("id").ok_or("falta id")?.to_string(),
        ip: mapa.get("ip").ok_or("falta ip")?.to_string(),
        port: mapa.get("port").ok_or("falta port")?.parse()?,
        node_port: mapa.get("node_port").ok_or("falta node_port")?.parse()?,
        slots_init: mapa.get("slots_init").ok_or("falta slots_init")?.parse()?,
        slots_end: mapa.get("slots_end").ok_or("falta slots_end")?.parse()?,
        role: mapa.get("role").cloned().unwrap_or_default(),
        replica_of: mapa.get("replica_of").cloned().unwrap_or_default(),
    })
}
