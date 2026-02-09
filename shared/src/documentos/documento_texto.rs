use super::ErrorDeserializacionDocTexto;

pub const DOC_TYPE_TEXTO: &str = "doc-type:texto";

#[derive(Debug)]
pub struct DocumentoTexto {
    pub lineas: Vec<String>,
}

impl DocumentoTexto {
    pub fn new(lineas: Vec<String>) -> Self {
        Self { lineas }
    }

    pub fn serializar(&self) -> String {
        let mut doc_serializado: String = format!("{DOC_TYPE_TEXTO}\n");
        doc_serializado.push_str(&format!("cantidad-lineas:{}\n", self.lineas.len()));

        for linea in &self.lineas {
            let bytes = linea.as_bytes();
            doc_serializado.push_str(&format!("{}:{}\n", bytes.len(), linea));
        }

        doc_serializado
    }

    pub fn deserializar(data: &str) -> Result<Self, ErrorDeserializacionDocTexto> {
        let mut lineas = data.lines();

        if lineas
            .next()
            .ok_or(ErrorDeserializacionDocTexto::HeaderTipoDeDocNoEncontrado)?
            != DOC_TYPE_TEXTO.trim_end()
        {
            return Err(ErrorDeserializacionDocTexto::TipoDeDocumentoInvalido);
        }

        let header_cantidad_lineas = lineas
            .next()
            .ok_or(ErrorDeserializacionDocTexto::HeaderCantidadLineasNoEncontrado)?;
        let (nombre_header_cant_lineas, cantidad_lineas_str) = header_cantidad_lineas
            .split_once(':')
            .ok_or(ErrorDeserializacionDocTexto::HeaderCantidadLineasInvalido)?;

        if nombre_header_cant_lineas != "cantidad-lineas" {
            return Err(ErrorDeserializacionDocTexto::HeaderCantidadLineasInvalido);
        }

        let cantidad_lineas: usize = cantidad_lineas_str
            .parse()
            .map_err(|_| ErrorDeserializacionDocTexto::ParseCantidadLineas)?;

        let mut renglones_documento: Vec<String> = Vec::with_capacity(cantidad_lineas);

        for _ in 0..cantidad_lineas {
            let linea = lineas
                .next()
                .ok_or(ErrorDeserializacionDocTexto::FaltanLineas)?;
            let (longitud_renglon_str, contenido_renglon) = linea
                .split_once(':')
                .ok_or(ErrorDeserializacionDocTexto::LineaMalFormateada)?;
            let longitud_renglon: usize = longitud_renglon_str
                .parse()
                .map_err(|_| ErrorDeserializacionDocTexto::ParseLongitudLinea)?;

            if contenido_renglon.len() != longitud_renglon {
                return Err(ErrorDeserializacionDocTexto::LongitudLineaInvalida);
            }

            renglones_documento.push(contenido_renglon.to_string());
        }

        Ok(DocumentoTexto {
            lineas: renglones_documento,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializa_ok() {
        let doc: DocumentoTexto = DocumentoTexto {
            lineas: vec![
                String::from("Primer renglon"),
                String::from("Segundo renglon"),
            ],
        };

        let serializado: String = doc.serializar();
        assert_eq!(
            serializado,
            concat!(
                "doc-type:texto\n",
                "cantidad-lineas:2\n",
                "14:Primer renglon\n",
                "15:Segundo renglon\n"
            )
        );
    }

    #[test]
    fn serializa_con_lineas_vacias_ok() {
        let doc: DocumentoTexto = DocumentoTexto {
            lineas: vec![
                String::from("Primer renglon"),
                String::from(""),
                String::from("Tercer renglon"),
            ],
        };

        let serializado: String = doc.serializar();
        assert_eq!(
            serializado,
            concat!(
                "doc-type:texto\n",
                "cantidad-lineas:3\n",
                "14:Primer renglon\n",
                "0:\n",
                "14:Tercer renglon\n"
            )
        );
    }

    #[test]
    fn deserializa_ok() {
        let doc_serializado: &str = concat!(
            "doc-type:texto\n",
            "cantidad-lineas:2\n",
            "14:Primer renglon\n",
            "15:Segundo renglon\n"
        );

        let documento: DocumentoTexto = DocumentoTexto::deserializar(doc_serializado).unwrap();
        assert_eq!(
            documento.lineas,
            vec![
                String::from("Primer renglon"),
                String::from("Segundo renglon"),
            ]
        );
    }

    #[test]
    fn deserializa_con_lineas_vacias_ok() {
        let doc_serializado: &str = concat!(
            "doc-type:texto\n",
            "cantidad-lineas:3\n",
            "14:Primer renglon\n",
            "0:\n",
            "14:Tercer renglon\n"
        );

        let documento: DocumentoTexto = DocumentoTexto::deserializar(doc_serializado).unwrap();
        assert_eq!(
            documento.lineas,
            vec![
                String::from("Primer renglon"),
                String::from(""),
                String::from("Tercer renglon"),
            ]
        );
    }

    #[test]
    fn retorna_error_header_tipo_documento_no_encontrado() {
        let doc_serializado: &str = "";

        let resultado = DocumentoTexto::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::HeaderTipoDeDocNoEncontrado
        );
    }

    #[test]
    fn retorna_error_tipo_documento_invalido() {
        let doc_serializado: &str = "doc-type:otro\ncantidad-lineas:1\n4:test\n";

        let resultado = DocumentoTexto::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::TipoDeDocumentoInvalido
        );
    }

    #[test]
    fn retorna_error_header_cantidad_lineas_no_encontrado() {
        let doc_serializado: &str = "doc-type:texto\n";

        let resultado = DocumentoTexto::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::HeaderCantidadLineasNoEncontrado
        );
    }

    #[test]
    fn retorna_error_header_cantidad_lineas_invalido() {
        let data = "doc-type:texto\ncantidadlineas:0\n";

        let resultado = DocumentoTexto::deserializar(data);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::HeaderCantidadLineasInvalido
        );
    }

    #[test]
    fn retorna_error_parse_cantidad_lineas() {
        let data = "doc-type:texto\ncantidad-lineas:cero\n";

        let resultado = DocumentoTexto::deserializar(data);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::ParseCantidadLineas
        );
    }

    #[test]
    fn retorna_error_faltan_lineas() {
        let data = "doc-type:texto\ncantidad-lineas:1\n";

        let resultado = DocumentoTexto::deserializar(data);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::FaltanLineas
        );
    }

    #[test]
    fn retorna_error_linea_mal_formateada() {
        let data = "doc-type:texto\ncantidad-lineas:1\n4test\n";

        let resultado = DocumentoTexto::deserializar(data);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::LineaMalFormateada
        );
    }

    #[test]
    fn retorna_error_parse_longitud_linea() {
        let data = "doc-type:texto\ncantidad-lineas:1\ncuatro:test\n";

        let resultado = DocumentoTexto::deserializar(data);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::ParseLongitudLinea
        );
    }

    #[test]
    fn retorna_error_longitud_linea_no_coincide() {
        let data = "doc-type:texto\ncantidad-lineas:1\n4:longitudMayorACuatro\n";

        let resultado = DocumentoTexto::deserializar(data);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocTexto::LongitudLineaInvalida
        );
    }
}
