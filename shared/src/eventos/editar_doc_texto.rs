#[derive(Debug)]
pub struct EditarDocTexto {
    pub usuario: String,
    pub ediciones: Vec<(usize, String)>,
}

impl EditarDocTexto {
    pub fn new(usuario: String, ediciones: Vec<(usize, String)>) -> Self {
        Self { usuario, ediciones }
    }

    pub fn serializar(&self) -> String {
        let mut mensaje = format!("EDIT_TEXT\nusuario:{}\n", self.usuario);
        for (linea, contenido) in &self.ediciones {
            mensaje.push_str(&format!("linea:{linea}\ncontenido:{contenido}\n"));
        }
        mensaje
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario: Option<String> = None;
        let mut ediciones: Vec<(usize, String)> = Vec::new();

        let mut lineas = mensaje.lines();

        if lineas.next()?.trim() != "EDIT_TEXT" {
            return None;
        }

        while let Some(linea) = lineas.next() {
            if let Some((clave, valor)) = linea.split_once(':') {
                match clave.trim() {
                    "usuario" => usuario = Some(valor.trim().to_string()),
                    "linea" => {
                        if let Ok(numero_linea) = valor.trim().parse::<usize>() {
                            if let Some(contenido_linea) = lineas.next() {
                                if let Some((clave_contenido, valor_contenido)) =
                                    contenido_linea.split_once(':')
                                {
                                    if clave_contenido.trim() == "contenido" {
                                        ediciones.push((
                                            numero_linea,
                                            valor_contenido.trim().to_string(),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        Some(EditarDocTexto {
            usuario: usuario?,
            ediciones,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje =
            "EDIT_TEXT\nusuario:usuario-1\nlinea:2\ncontenido:contenido editado en la linea 2\n";

        let resultado: EditarDocTexto = EditarDocTexto::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
        assert_eq!(
            resultado.ediciones,
            vec![(2, "contenido editado en la linea 2".to_string())]
        );
    }

    #[test]
    fn obtiene_parametros_mensaje_multiples_ediciones() {
        let mensaje = "EDIT_TEXT\nusuario:usuario-1\nlinea:2\ncontenido:contenido editado en la linea 2\nlinea:3\ncontenido:contenido editado en la linea 3\n";

        let resultado: EditarDocTexto = EditarDocTexto::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
        assert_eq!(
            resultado.ediciones,
            vec![
                (2, "contenido editado en la linea 2".to_string()),
                (3, "contenido editado en la linea 3".to_string())
            ]
        );
    }
}
