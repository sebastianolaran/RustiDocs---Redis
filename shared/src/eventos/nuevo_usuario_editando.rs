#[derive(Debug)]
pub struct NuevoUsuarioEditando {
    pub documento: String,
    pub usuarios_editando: Vec<String>,
    pub contenido: String,
}

impl NuevoUsuarioEditando {
    pub fn new(documento: String, usuarios_editando: Vec<String>, contenido: String) -> Self {
        Self {
            documento,
            usuarios_editando,
            contenido,
        }
    }

    pub fn serializar(&self) -> String {
        format!(
            "NEW_USER_JOIN\ndocumento:{}\nusuarios:{}\ncontenido:<\n{}>\n",
            self.documento,
            self.usuarios_editando.join(","),
            self.contenido
        )
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut documento: Option<String> = None;
        let mut usuarios_editando: Option<Vec<String>> = None;
        let mut contenido: Option<String> = None;

        let mut lineas = mensaje.lines();

        if lineas.next()?.trim() != "NEW_USER_JOIN" {
            return None;
        }

        while let Some(linea) = lineas.next() {
            if let Some((clave, valor)) = linea.split_once(':') {
                match clave.trim() {
                    "documento" => documento = Some(valor.trim().to_string()),
                    "usuarios" => {
                        let usuarios = valor
                            .trim()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .collect();
                        usuarios_editando = Some(usuarios);
                    }
                    "contenido" => {
                        if valor.trim() != "<" {
                            return None; // Esperamos exactamente `contenido:<`
                        }

                        let mut contenido_lines = Vec::new();
                        for linea_contenido in lineas.by_ref() {
                            if linea_contenido.trim() == ">" {
                                break;
                            }
                            contenido_lines.push(linea_contenido);
                        }

                        contenido = Some(contenido_lines.join("\n"));
                    }
                    _ => {}
                }
            }
        }

        Some(Self {
            documento: documento?,
            usuarios_editando: usuarios_editando?,
            contenido: contenido?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "NEW_USER_JOIN\ndocumento:doc-prueba\nusuarios:usuario-1,usuario-2\ncontenido:<\ndoc-type:texto\ncantidad-lineas:2\n14:Primer renglon\n15:Segundo renglon\n>\n";

        let resultado: NuevoUsuarioEditando = NuevoUsuarioEditando::deserializar(mensaje).unwrap();

        assert_eq!(
            resultado.contenido,
            "doc-type:texto\ncantidad-lineas:2\n14:Primer renglon\n15:Segundo renglon"
        );
        assert_eq!(resultado.documento, "doc-prueba");
        assert_eq!(resultado.usuarios_editando, vec!["usuario-1", "usuario-2"]);
    }
}
