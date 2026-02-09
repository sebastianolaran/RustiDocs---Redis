#[derive(Debug)]
pub struct UsuarioEditandoAbandona {
    pub documento: String,
    pub usuarios_editando: Vec<String>,
}

impl UsuarioEditandoAbandona {
    pub fn new(documento: String, usuarios_editando: Vec<String>) -> Self {
        Self {
            documento,
            usuarios_editando,
        }
    }

    pub fn serializar(&self) -> String {
        format!(
            "USER_LEAVE\ndocumento:{}\nusuarios:{}\n",
            self.documento,
            self.usuarios_editando.join(","),
        )
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut documento: Option<String> = None;
        let mut usuarios_editando: Option<Vec<String>> = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "USER_LEAVE" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                match clave.trim() {
                    "documento" => documento = Some(valor.trim().to_string()),
                    "usuarios" => {
                        let usuarios: Vec<String> = valor
                            .trim()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .collect();
                        usuarios_editando = Some(usuarios);
                    }
                    _ => {}
                }
            }
        }

        Some(Self {
            documento: documento?,
            usuarios_editando: usuarios_editando?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "USER_LEAVE\ndocumento:doc-prueba\nusuarios:usuario-1,usuario-2\n";
        let resultado: UsuarioEditandoAbandona =
            UsuarioEditandoAbandona::deserializar(mensaje).unwrap();

        assert_eq!(resultado.documento, "doc-prueba");
        assert_eq!(resultado.usuarios_editando, vec!["usuario-1", "usuario-2"]);
    }
}
