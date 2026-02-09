use std::collections::HashMap;
use std::io::{Error, ErrorKind};
use std::path::PathBuf;
use std::{env, fs};

use chrono::prelude::*;
use rand::prelude::ThreadRng;
use rand::{Rng, rng};

use crate::protocolo_resp::ValorRESP;

const LONGITUD_ID: usize = 40;

pub fn generar_id() -> String {
    let mut id: String = String::with_capacity(LONGITUD_ID);
    let caracteres_validos: Vec<char> = "0123456789abcdef".chars().collect();
    let mut rng: ThreadRng = rng();
    let n: usize = rng.random_range(0..caracteres_validos.len());

    for _ in 0..LONGITUD_ID {
        id.push(caracteres_validos[n]);
    }
    id
}

pub fn generar_timestamp() -> String {
    Utc::now().to_string()
}

pub fn parse_ini(input: &str) -> Vec<HashMap<String, String>> {
    let mut sections = Vec::new();
    let mut current: Option<HashMap<String, String>> = None;

    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(m) = current.take() {
                sections.push(m);
            }
            current = Some(HashMap::new());
        } else if let Some(idx) = line.find('=') {
            if let Some(m) = current.as_mut() {
                let key = line[..idx].trim().to_string();
                let val = line[idx + 1..].trim().to_string();
                m.insert(key, val);
            }
        }
    }
    if let Some(m) = current {
        sections.push(m);
    }
    sections
}

pub fn obtener_direccion_config(path: &str) -> Result<(String, String), Error> {
    let base_path: PathBuf = env::current_dir()?;
    let full_path: PathBuf = base_path.join(path);

    let contents = fs::read_to_string(&full_path)?;
    let binding = parse_ini(&contents);
    let seccion: &HashMap<String, String> = binding.first().ok_or(Error::new(
        ErrorKind::InvalidData,
        "No se encontró la sección",
    ))?;
    let ip = seccion
        .get("ip")
        .cloned()
        .unwrap_or_else(|| "127.0.0.1".into());
    let id = seccion.get("id").cloned().unwrap_or_else(|| "1".into());
    let puerto = seccion
        .get("port")
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(6379);

    let ip_puerto = format!("{ip}:{puerto}");

    Ok((ip_puerto, id))
}

/////////////////////////////////////////////
pub fn is_escritura(cmd: &str) -> bool {
    matches!(
        cmd,
        // String
        "SET" | "DEL" | "INCR" | "DECR" | "APPEND"
        // Lista
        | "LPUSH" | "RPUSH" | "LPOP" | "RPOP"
        // Set
        | "SADD"
    )
}

pub fn is_lectura(cmd: &str) -> bool {
    matches!(
        cmd,
        // String
        "GET" | "EXISTS"
        // Lista
        | "LRANGE" | "LLEN"
        // Set
        | "SMEMBERS" | "SISMEMBER" | "SCARD"
    )
}

// En tu módulo principal
// Llevará el formato MOVED <slot> <ip:port> COMANDO KEY VALOR ..
pub fn moved(ip: String, slot: u16, items: &[ValorRESP]) -> ValorRESP {
    let mut resp = vec![
        ValorRESP::BulkString("MOVED".into()),
        ValorRESP::BulkString(ip),
        ValorRESP::BulkString(slot.to_string()),
    ];

    for item in items {
        match item {
            ValorRESP::BulkString(s) => resp.push(ValorRESP::BulkString(s.to_string())),
            _ => return ValorRESP::SimpleError("MOVED".into(), "Invalid item type".into()),
        }
    }
    ValorRESP::Array(resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genera_un_id_random() {
        assert_eq!(generar_id().len(), LONGITUD_ID);
    }

    #[test]
    fn genera_un_timestamp() {
        let timestamp: String = generar_timestamp();
        assert!(timestamp.parse::<DateTime<Utc>>().is_ok());
    }
}
