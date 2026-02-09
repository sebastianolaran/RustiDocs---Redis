pub struct UsuarioDesconectadoDoc {
    pub usuario: String,
}

impl UsuarioDesconectadoDoc {
    pub fn new(usuario: String) -> Self {
        Self { usuario }
    }

    pub fn serializar(&self) -> String {
        format!("DISCONNECT_DOC\nusuario:{}\n", self.usuario)
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario: Option<String> = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "DISCONNECT_DOC" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                if clave.trim() == "usuario" {
                    usuario = Some(valor.trim().to_string())
                }
            }
        }

        Some(UsuarioDesconectadoDoc { usuario: usuario? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "DISCONNECT_DOC\nusuario:usuario-1\n";

        let resultado: UsuarioDesconectadoDoc =
            UsuarioDesconectadoDoc::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
    }
}
