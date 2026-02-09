use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use chrono::{DateTime, Utc};

/// Logger para registrar eventos con timestamp
pub struct Logger {
    log_path: PathBuf,
}

impl Logger {
    /// Crea una nueva instancia de Logger
    pub fn new(path: PathBuf) -> Self {
        Self { log_path: path }
    }

    /// Escribe un evento en el archivo de log con timestamp
    pub fn log_event(&self, mensaje: String) {
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let timestamp = Self::timestamp();
            let _ = writeln!(file, "[{}] {}", timestamp, &mensaje);
        }
    }

    /// Genera el timestamp en formato RFC 3339 (por ejemplo: 2025-06-18T21:45:00Z)
    fn timestamp() -> String {
        let now: DateTime<Utc> = Utc::now();
        now.to_rfc3339()
    }
}
