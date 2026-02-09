#[derive(Debug)]
pub struct CambioEstadoDoc {
    pub documento: String,
    pub nuevo_estado: String,
}

impl CambioEstadoDoc {
    pub fn new(documento: String, nuevo_estado: String) -> Self {
        Self {
            documento,
            nuevo_estado,
        }
    }

    pub fn serializar(&self) -> String {
        format!(
            "DOC_STATE_CHANGE\ndocumento:{}\nnuevo_estado:<\n{}>\n",
            self.documento, self.nuevo_estado
        )
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut documento: Option<String> = None;
        let mut nuevo_estado: Option<String> = None;

        let mut lineas = mensaje.lines();

        if lineas.next()?.trim() != "DOC_STATE_CHANGE" {
            return None;
        }

        while let Some(linea) = lineas.next() {
            if let Some((clave, valor)) = linea.split_once(':') {
                match clave.trim() {
                    "documento" => documento = Some(valor.trim().to_string()),
                    "nuevo_estado" => {
                        if valor.trim() != "<" {
                            return None;
                        }

                        let mut estado_lines = Vec::new();
                        for linea_estado in lineas.by_ref() {
                            if linea_estado.trim() == ">" {
                                break;
                            }
                            estado_lines.push(linea_estado);
                        }

                        nuevo_estado = Some(estado_lines.join("\n"));
                    }
                    _ => {}
                }
            }
        }

        Some(Self {
            documento: documento?,
            nuevo_estado: nuevo_estado?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "DOC_STATE_CHANGE\ndocumento:doc-prueba\nnuevo_estado:<\ndoc-type:texto\ncantidad-lineas:2\n14:Primer renglon\n15:Segundo renglon\n>\n";
        let resultado = CambioEstadoDoc::deserializar(mensaje).unwrap();

        assert_eq!(
            resultado.nuevo_estado,
            "doc-type:texto\ncantidad-lineas:2\n14:Primer renglon\n15:Segundo renglon"
        );
        assert_eq!(resultado.documento, "doc-prueba");
    }
}
