// ────────────────────────────────────────────────────────────────
//  MÓDULO: net
//
//  • Capa única que habla TCP y codifica/decodifica RESP.
//  • El resto del programa NO toca sockets ni buffers binarios.
// ────────────────────────────────────────────────────────────────

use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread::{self, JoinHandle},
};

use shared::{
    aes::{CRYPTO_KEY, CryptoCtx, PREFIX_LEN_BYTES},
    protocolo_resp::{ConstructorRESP, ValorRESP},
};

pub struct Net {
    writer: Option<TcpStream>,
    reader_th: Option<JoinHandle<()>>,
    inbox_rx: Option<Receiver<ValorRESP>>,
    current_addr: Option<String>,
    conectado: Arc<AtomicBool>,
    crypto_ctx: Arc<CryptoCtx>,
}

impl Net {
    pub fn new() -> Self {
        Self {
            writer: None,
            reader_th: None,
            inbox_rx: None,
            current_addr: None,
            conectado: Arc::new(AtomicBool::new(false)),
            crypto_ctx: Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        }
    }

    pub fn connect(&mut self, addr: &str) -> std::io::Result<()> {
        println!("Se conectó a: {}", addr);

        let stream_write = TcpStream::connect(addr)?;

        stream_write.set_nonblocking(false)?;

        self.conectado.store(true, Ordering::SeqCst);
        let mut stream_reader = stream_write.try_clone()?;

        let (tx, rx) = mpsc::channel();

        let conectado = self.conectado.clone();
        let crypto = self.crypto_ctx.clone();
        self.reader_th = Some(thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let mut acumulador_cifrado = Vec::new();

            println!("[Net-reader] Iniciando hilo lector...");

            while conectado.load(Ordering::SeqCst) {
                println!("[Net-reader] Esperando datos...");
                conectado.store(true, Ordering::SeqCst);

                match stream_reader.read(&mut buf) {
                    Ok(0) => {
                        println!("[Net-reader] EOF, cerrando hilo lector");
                        conectado.store(false, Ordering::SeqCst);
                        break;
                    }
                    Ok(n) => {
                        println!(
                            "[Net-reader] Recibidos {} bytes raw (cifrados): {:?}",
                            n,
                            &buf[..n]
                        );
                        acumulador_cifrado.extend_from_slice(&buf[..n]);

                        loop {
                            if acumulador_cifrado.len() < PREFIX_LEN_BYTES {
                                break;
                            }

                            let len_bytes = &acumulador_cifrado[..PREFIX_LEN_BYTES];
                            let msg_len =
                                u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;

                            if acumulador_cifrado.len() < PREFIX_LEN_BYTES + msg_len {
                                break;
                            }

                            let encrypted_msg = acumulador_cifrado
                                [PREFIX_LEN_BYTES..PREFIX_LEN_BYTES + msg_len]
                                .to_vec();

                            match crypto.decrypt(&encrypted_msg) {
                                Ok(decrypted_bytes) => {
                                    if let Ok(cadena_resp) = std::str::from_utf8(&decrypted_bytes) {
                                        println!(
                                            "[Net-reader] Mensaje descifrado y UTF-8: {:?}",
                                            cadena_resp
                                        );

                                        let mut acumulador_mensaje_resp = cadena_resp.to_string();

                                        while let Ok((valor, consumidos)) =
                                            ConstructorRESP::parsear_fragmentado(
                                                &acumulador_mensaje_resp,
                                            )
                                        {
                                            acumulador_mensaje_resp.drain(..consumidos);
                                            println!(
                                                "[Net-reader] Enviando valor RESP: {:?}",
                                                valor
                                            );
                                            let _ = tx.send(valor);
                                        }
                                    } else {
                                        println!(
                                            "[Net-reader] Error UTF-8 al parsear datos desencriptados"
                                        );
                                    }
                                }
                                Err(e) => {
                                    println!("[Net-reader] Error al desencriptar mensaje: {}", e);
                                }
                            }

                            acumulador_cifrado.drain(..PREFIX_LEN_BYTES + msg_len);
                        }
                    }
                    Err(e) => {
                        println!("[Net-reader] Error de lectura: {}", e);
                        conectado.store(false, Ordering::SeqCst);
                        break;
                    }
                }
            }

            println!("[Net-reader] Hilo lector terminado");
        }));

        self.writer = Some(stream_write);
        self.inbox_rx = Some(rx);
        self.current_addr = Some(addr.to_string());

        Ok(())
    }

    pub fn disconnect(&mut self) {
        // Marcar como desconectado para que el hilo termine
        self.conectado.store(false, Ordering::SeqCst);

        if let Some(stream) = self.writer.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        if let Some(h) = self.reader_th.take() {
            let _ = h.join();
        }
        self.inbox_rx = None;
        self.current_addr = None;
    }

    fn send_raw(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        // Escritura no bloqueante
        if let Some(stream) = &mut self.writer {
            let datos_encriptados = self.crypto_ctx.encrypt_and_prefix_len(bytes);
            match stream.write_all(&datos_encriptados) {
                Ok(_) => {
                    stream.flush()?;
                    println!("[Net-send] Datos enviados exitosamente");
                    Ok(())
                }
                Err(e) => {
                    println!("[Net-send] Error enviando datos: {}", e);
                    Err(e)
                }
            }
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "no connection",
            ))
        }
    }

    pub fn send_array(&mut self, parts: &[&str]) {
        let arr = ValorRESP::Array(
            parts
                .iter()
                .map(|p| ValorRESP::BulkString((*p).to_string()))
                .collect(),
        );
        let msg = ConstructorRESP::valor_resp_a_string(&arr);
        println!("[Net-send] Enviando array: {:?}", parts);
        println!("[Net-send] Mensaje RESP generado: {:?}", msg);
        let _ = self.send_raw(msg.as_bytes());
    }

    pub fn publish(&mut self, canal: &str, payload: &str) {
        self.send_array(&["PUBLISH", canal, payload]);
    }

    pub fn drain(&mut self) -> Vec<ValorRESP> {
        let mut out = Vec::new();
        if let Some(rx) = &self.inbox_rx {
            while let Ok(valor) = rx.try_recv() {
                out.push(valor);
            }
        }
        out
    }

    pub fn is_connected(&self) -> bool {
        self.conectado.load(Ordering::SeqCst)
    }

    pub fn current_addr(&self) -> Option<&String> {
        self.current_addr.as_ref()
    }
}
