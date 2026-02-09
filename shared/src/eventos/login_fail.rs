#[derive(Debug)]
pub struct LoginFail {
    pub usuario: String,
}

impl LoginFail {
    pub fn new(usuario: String) -> Self {
        Self { usuario }
    }

    pub fn serializar(&self) -> String {
        format!("LOGIN_FAIL\nusuario:{}\n", self.usuario)
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "LOGIN_FAIL" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                if clave.trim() == "usuario" {
                    usuario = Some(valor.trim().to_string());
                }
            }
        }

        Some(LoginFail { usuario: usuario? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "LOGIN_FAIL\nusuario:usuario-1\n";

        let resultado: LoginFail = LoginFail::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
    }
}
