use super::ErrorDeserializacionDocCalculo;

pub const DOC_TYPE_CALCULO: &str = "doc-type:calculo";
const TAMANIO_FILAS: usize = 10;
const TAMANIO_COLUMNAS: usize = 10;

#[derive(Debug)]
pub struct DocumentoCalculo {
    pub filas: Vec<Vec<String>>,
}

impl DocumentoCalculo {
    pub fn new(filas: Vec<Vec<String>>) -> Self {
        Self { filas }
    }

    pub fn crear_vacio() -> Self {
        DocumentoCalculo {
            filas: vec![vec!["".to_string(); TAMANIO_COLUMNAS]; TAMANIO_FILAS],
        }
    }

    pub fn serializar(&self) -> String {
        let mut doc_serializado: String = format!("{DOC_TYPE_CALCULO}\n");
        let cantidad_filas: usize = self.filas.len();
        let cantidad_columnas: usize = self.filas.first().map_or(0, |fila| fila.len());

        doc_serializado.push_str(&format!("filas:{cantidad_filas}\n"));
        doc_serializado.push_str(&format!("columnas:{cantidad_columnas}\n"));

        for fila in &self.filas {
            let mut linea: String = String::new();
            for (indice, celda) in fila.iter().enumerate() {
                if indice > 0 {
                    linea.push('|');
                }
                let bytes = celda.as_bytes();
                linea.push_str(&format!("{}:{}", bytes.len(), celda));
            }
            doc_serializado.push_str(&linea);
            doc_serializado.push('\n');
        }

        doc_serializado
    }

    pub fn deserializar(data: &str) -> Result<Self, ErrorDeserializacionDocCalculo> {
        let mut lineas = data.lines();

        if lineas
            .next()
            .ok_or(ErrorDeserializacionDocCalculo::HeaderTipoDeDocNoEncontrado)?
            != DOC_TYPE_CALCULO.trim_end()
        {
            return Err(ErrorDeserializacionDocCalculo::TipoDeDocumentoInvalido);
        }

        let header_filas = lineas
            .next()
            .ok_or(ErrorDeserializacionDocCalculo::HeaderCantidadFilasNoEncontrado)?;
        let header_columnas = lineas
            .next()
            .ok_or(ErrorDeserializacionDocCalculo::HeaderCantidadColumnasNoEncontrado)?;

        let filas: usize = header_filas
            .strip_prefix("filas:")
            .ok_or(ErrorDeserializacionDocCalculo::HeaderCantidadFilasInvalido)?
            .parse()
            .map_err(|_| ErrorDeserializacionDocCalculo::ParseCantidadFilas)?;

        let columnas: usize = header_columnas
            .strip_prefix("columnas:")
            .ok_or(ErrorDeserializacionDocCalculo::HeaderCantidadColumnasInvalido)?
            .parse()
            .map_err(|_| ErrorDeserializacionDocCalculo::ParseCantidadColumnas)?;

        let mut resultado = Vec::with_capacity(filas);

        for _ in 0..filas {
            let linea = lineas
                .next()
                .ok_or(ErrorDeserializacionDocCalculo::FaltanFilas)?;
            let celdas_str: Vec<&str> = linea.split('|').collect();

            if celdas_str.len() != columnas {
                return Err(ErrorDeserializacionDocCalculo::FilaMalFormateada);
            }

            let mut fila: Vec<String> = Vec::with_capacity(columnas);

            for celda_str in celdas_str {
                let (longitud_celda_str, contenido_celda) = celda_str
                    .split_once(':')
                    .ok_or(ErrorDeserializacionDocCalculo::FilaMalFormateada)?;
                let len: usize = longitud_celda_str
                    .parse()
                    .map_err(|_| ErrorDeserializacionDocCalculo::ParseLongitudCelda)?;
                if contenido_celda.len() != len {
                    return Err(ErrorDeserializacionDocCalculo::LongitudCeldaInvalida);
                }
                fila.push(contenido_celda.to_string());
            }

            resultado.push(fila);
        }

        Ok(DocumentoCalculo { filas: resultado })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializa_ok() {
        let doc: DocumentoCalculo = DocumentoCalculo {
            filas: vec![
                vec!["Fila1Col1".to_string(), "Fila1Col2".to_string()],
                vec!["Fila2Col1".to_string(), "Fila2Col2".to_string()],
            ],
        };

        let serializado: String = doc.serializar();
        assert_eq!(
            serializado,
            concat!(
                "doc-type:calculo\n",
                "filas:2\n",
                "columnas:2\n",
                "9:Fila1Col1|9:Fila1Col2\n",
                "9:Fila2Col1|9:Fila2Col2\n",
            )
        );
    }

    #[test]
    fn deserializa_ok() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:2\n",
            "columnas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "9:Fila2Col1|9:Fila2Col2\n",
        );

        let documento: DocumentoCalculo = DocumentoCalculo::deserializar(doc_serializado).unwrap();
        assert_eq!(
            documento.filas,
            vec![
                vec!["Fila1Col1".to_string(), "Fila1Col2".to_string()],
                vec!["Fila2Col1".to_string(), "Fila2Col2".to_string()],
            ]
        );
    }

    #[test]
    fn deserializa_con_celdas_vacias() {
        let doc_serializado = &DocumentoCalculo::crear_vacio().serializar();

        let documento: DocumentoCalculo = DocumentoCalculo::deserializar(doc_serializado).unwrap();
        assert_eq!(
            documento.filas,
            vec![vec!["".to_string(); TAMANIO_COLUMNAS]; TAMANIO_FILAS]
        );
    }

    #[test]
    fn retorna_error_header_tipo_documento_no_encontrado() {
        let doc_serializado: &str = "";

        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::HeaderTipoDeDocNoEncontrado
        );
    }

    #[test]
    fn retorna_error_tipo_documento_invalido() {
        let doc_serializado: &str = "doc-type:texto\ncantidad-lineas:1\n4:test\n";

        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::TipoDeDocumentoInvalido
        );
    }

    #[test]
    fn retorna_error_header_filas_no_encontrado() {
        let doc_serializado: &str = concat!("doc-type:calculo\n",);
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::HeaderCantidadFilasNoEncontrado
        );
    }

    #[test]
    fn retorna_error_header_columnas_no_encontrado() {
        let doc_serializado: &str = concat!("doc-type:calculo\n", "filas:2\n",);
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::HeaderCantidadColumnasNoEncontrado
        );
    }

    #[test]
    fn retorna_error_header_filas_invalido() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "columnas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "9:Fila2Col1|9:Fila2Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::HeaderCantidadFilasInvalido
        );
    }

    #[test]
    fn retorna_error_header_columnas_invalido() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "fialas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "9:Fila2Col1|9:Fila2Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::HeaderCantidadFilasInvalido
        );
    }

    #[test]
    fn retorna_error_parse_cantidad_filas() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:dos\n",
            "columnas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "9:Fila2Col1|9:Fila2Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::ParseCantidadFilas
        );
    }

    #[test]
    fn retorna_error_parse_cantidad_columnas() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:2\n",
            "columnas:dos\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "9:Fila2Col1|9:Fila2Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::ParseCantidadColumnas
        );
    }

    #[test]
    fn retorna_error_faltan_filas() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:2\n",
            "columnas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::FaltanFilas
        );
    }

    #[test]
    fn retorna_error_fila_mal_formateada() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:2\n",
            "columnas:2\n",
            "9:Fila1Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::FilaMalFormateada
        );
    }

    #[test]
    fn retorna_error_parse_longitud_celda() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:2\n",
            "columnas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "nueve:Fila2Col1|9:Fila2Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::ParseLongitudCelda
        );
    }

    #[test]
    fn retorna_error_longitud_celda_invalida() {
        let doc_serializado: &str = concat!(
            "doc-type:calculo\n",
            "filas:2\n",
            "columnas:2\n",
            "9:Fila1Col1|9:Fila1Col2\n",
            "2:Fila2Col1|9:Fila2Col2\n",
        );
        let resultado = DocumentoCalculo::deserializar(doc_serializado);

        assert!(resultado.is_err());
        assert_eq!(
            resultado.unwrap_err(),
            ErrorDeserializacionDocCalculo::LongitudCeldaInvalida
        );
    }
}
