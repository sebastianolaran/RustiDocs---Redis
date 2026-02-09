/// Mapea una llave a un hash slot
///
/// Siguiendo la documentación de Redis, el algoritmo crc16 utiliza:
/// - Polinomio: 0x1021 (x^16 + x^12 + x^5 + 1)
/// - Inicialización: 0x0000
/// - No refleja bytes ni la salida
/// - No aplica XOR a la salida
/// - El valor calculado para la cadena `"123456789"` es `0x31C3`.
pub fn calcular_hash_slot(llave: &str) -> u16 {
    let llave_slice_bytes: &[u8] = llave.as_bytes();
    let mut crc: u32 = 0;
    let poly: u32 = 0x1021;

    for &byte in llave_slice_bytes {
        crc ^= (byte as u32) << 8;
        for _ in 0..8 {
            crc <<= 1;
            if (crc & 0x10000) != 0 {
                crc ^= poly;
            }
        }
    }

    (crc & 0xFFFF) as u16 % 16384
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calcula_un_hash_slot() {
        let llave: &str = "123456789";
        assert_eq!(calcular_hash_slot(llave), 0x31C3);
    }
}
