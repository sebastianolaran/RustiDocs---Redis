use aes::{
    Aes128,
    cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray},
};

const BLK: usize = 16;
pub const PREFIX_LEN_BYTES: usize = 4;
pub const CRYPTO_KEY: &[u8; 16] = b"0123456789abcdef";

pub struct CryptoCtx {
    key: [u8; 16],
}

impl CryptoCtx {
    pub fn new(key: [u8; 16]) -> Self {
        Self { key }
    }
    // PKCS#7 bien cortito
    fn pad(mut v: Vec<u8>) -> Vec<u8> {
        let p = BLK - (v.len() % BLK);
        v.extend(std::iter::repeat(p as u8).take(p));
        v
    }
    fn unpad(v: &[u8]) -> Result<&[u8], &'static str> {
        if v.is_empty() || v.len() % BLK != 0 {
            return Err("tam inválido");
        }
        let p = *v.last().unwrap() as usize;
        if p == 0 || p > BLK || p > v.len() {
            return Err("padding inválido");
        }
        if !v[v.len() - p..].iter().all(|&b| b as usize == p) {
            return Err("padding corrupto");
        }
        Ok(&v[..v.len() - p])
    }

    /// AES-128-ECB encrypt (sin IV)
    pub fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        let cipher = Aes128::new(GenericArray::from_slice(&self.key));
        let mut data = Self::pad(plaintext.to_vec());
        for chunk in data.chunks_mut(BLK) {
            let mut g = GenericArray::clone_from_slice(chunk);
            cipher.encrypt_block(&mut g);
            chunk.copy_from_slice(&g);
        }
        data
    }

    /// AES-128-ECB decrypt (sin IV)
    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, &'static str> {
        if ciphertext.is_empty() || ciphertext.len() % BLK != 0 {
            return Err("ciphertext inválido");
        }
        let cipher = Aes128::new(GenericArray::from_slice(&self.key));
        let mut out = ciphertext.to_vec();
        for chunk in out.chunks_mut(BLK) {
            let mut g = GenericArray::clone_from_slice(chunk);
            cipher.decrypt_block(&mut g);
            chunk.copy_from_slice(&g);
        }
        Ok(Self::unpad(&out)?.to_vec())
    }

    pub fn encrypt_and_prefix_len(&self, plaintext: &[u8]) -> Vec<u8> {
        let encrypted = self.encrypt(plaintext);
        let len = (encrypted.len() as u32).to_be_bytes();
        let mut out = Vec::with_capacity(PREFIX_LEN_BYTES + encrypted.len());
        out.extend_from_slice(&len);
        out.extend_from_slice(&encrypted);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cifra_y_descifra_simples() {
        let crypto = CryptoCtx::new(*CRYPTO_KEY);
        let mensaje = b"mensaje";
        let cifrado = crypto.encrypt(mensaje);
        let descifrado = crypto.decrypt(&cifrado).unwrap();
        assert_eq!(descifrado, mensaje);
    }

    #[test]
    fn cifra_prefijado_y_lee_prefijo() {
        let crypto = CryptoCtx::new(*CRYPTO_KEY);
        let mensaje = b"mensaje";
        let con_prefijo = crypto.encrypt_and_prefix_len(mensaje);

        assert!(con_prefijo.len() > PREFIX_LEN_BYTES);

        let tam = u32::from_be_bytes(con_prefijo[..PREFIX_LEN_BYTES].try_into().unwrap()) as usize;
        assert_eq!(tam, con_prefijo.len() - PREFIX_LEN_BYTES);

        let cifrado = &con_prefijo[PREFIX_LEN_BYTES..];
        let descifrado = crypto.decrypt(cifrado).unwrap();
        assert_eq!(descifrado, mensaje);
    }

    #[test]
    fn falla_si_cifrado_no_es_multiplo_de_bloque() {
        let crypto = CryptoCtx::new(*CRYPTO_KEY);
        let datos = vec![0u8; 17];
        assert!(crypto.decrypt(&datos).is_err());
    }
}
