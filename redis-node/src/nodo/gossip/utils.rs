use chrono::Utc;

/// Devuelve el timestamp actual en segundos desde la era UNIX.
pub fn timestamp_actual() -> u64 {
    Utc::now().timestamp() as u64
}

/// Devuelve el tiempo transcurrido desde un timestamp dado hasta ahora.
/// Siempre devuelve un valor no negativo.
pub fn tiempo_transcurrido(timestamp: u64) -> u64 {
    timestamp_actual().saturating_sub(timestamp)
}
