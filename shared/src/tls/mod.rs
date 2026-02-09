use rustls::{Certificate, ClientConfig, PrivateKey, RootCertStore, ServerConfig};
use rustls_pemfile::{certs, pkcs8_private_keys, rsa_private_keys};
use std::{
    fs::File,
    io::{self, BufReader},
    path::PathBuf,
    sync::Arc,
};

pub fn load_certs(path: &str) -> io::Result<Vec<Certificate>> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    Ok(certs(&mut reader)?
        .into_iter()
        .map(Certificate)
        .collect::<Vec<_>>())
}

pub fn load_private_key(path: &str) -> io::Result<PrivateKey> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut keys = pkcs8_private_keys(&mut reader)?;
    if let Some(k) = keys.pop() {
        return Ok(PrivateKey(k));
    }
    // reintentar RSA…
    let mut reader = BufReader::new(File::open(path)?);
    let mut keys = rsa_private_keys(&mut reader)?;
    keys.pop()
        .map(PrivateKey)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no key found"))
}

pub fn make_server_config() -> io::Result<Arc<ServerConfig>> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cert_path = base.join("src").join("certs").join("server.crt");
    let key_path = base.join("src").join("certs").join("server.key");

    let certs = load_certs(cert_path.to_str().unwrap())?;
    let key = load_private_key(key_path.to_str().unwrap())?;
    let cfg = ServerConfig::builder()
        .with_safe_defaults()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    Ok(Arc::new(cfg))
}
pub fn make_client_config() -> io::Result<Arc<ClientConfig>> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ca_path = base.join("src").join("certs").join("ca.pem");
    let mut roots = RootCertStore::empty();
    for cert in load_certs(ca_path.to_str().unwrap())? {
        roots.add(&cert).unwrap();
    }
    let cfg = ClientConfig::builder()
        .with_safe_defaults()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(cfg))
}
