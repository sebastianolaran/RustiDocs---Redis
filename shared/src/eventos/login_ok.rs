#[derive(Debug)]
pub struct LoginOk {
    pub usuario: String,
}

impl LoginOk {
    pub fn new(usuario: String) -> Self {
        Self { usuario }
    }

    pub fn serializar(&self) -> String {
        format!("LOGIN_OK\nusuario:{}\n", self.usuario)
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "LOGIN_OK" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                if clave.trim() == "usuario" {
                    usuario = Some(valor.trim().to_string());
                }
            }
        }

        Some(LoginOk { usuario: usuario? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "LOGIN_OK\nusuario:usuario-1\n";

        let resultado: LoginOk = LoginOk::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
    }
}
