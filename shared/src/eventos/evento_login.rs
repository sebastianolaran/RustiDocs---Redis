#[derive(Debug)]
pub struct EventoLogin {
    pub usuario: String,
}

impl EventoLogin {
    pub fn new(usuario: String) -> Self {
        Self { usuario }
    }

    pub fn serializar(&self) -> String {
        format!("LOGIN\nusuario:{}\n", self.usuario)
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "LOGIN" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                if clave.trim() == "usuario" {
                    usuario = Some(valor.trim().to_string());
                }
            }
        }

        Some(EventoLogin { usuario: usuario? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "LOGIN\nusuario:usuario-1\n";

        let resultado: EventoLogin = EventoLogin::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
    }
}
