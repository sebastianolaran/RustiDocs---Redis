#[derive(Debug)]
pub struct ValidarCredenciales {
    pub usuario: String,
    pub contrasenia: String,
}

impl ValidarCredenciales {
    pub fn new(usuario: String, contrasenia: String) -> Self {
        Self {
            usuario,
            contrasenia,
        }
    }

    pub fn serializar(&self) -> String {
        format!(
            "VALIDATE_CREDENTIALS\nusuario:{}\ncontrasenia:{}\n",
            self.usuario, self.contrasenia
        )
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario = None;
        let mut contrasenia = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "VALIDATE_CREDENTIALS" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                match clave.trim() {
                    "usuario" => usuario = Some(valor.trim().to_string()),
                    "contrasenia" => contrasenia = Some(valor.trim().to_string()),
                    _ => {}
                }
            }
        }

        Some(Self {
            usuario: usuario?,
            contrasenia: contrasenia?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "VALIDATE_CREDENTIALS\nusuario:usuario-1\ncontrasenia:clave\n";

        let resultado = ValidarCredenciales::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1".to_string());
        assert_eq!(resultado.contrasenia, "clave".to_string());
    }
}
