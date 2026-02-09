#[derive(Debug)]
pub struct EstadoCatalogoDocs {
    pub catalogo_docs: Vec<String>,
}

impl EstadoCatalogoDocs {
    pub fn new(catalogo_docs: Vec<String>) -> Self {
        Self { catalogo_docs }
    }

    pub fn serializar(&self) -> String {
        format!("DOC_LIST\ncatalogo_docs:{}\n", self.catalogo_docs.join(","),)
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut catalogo_docs: Option<Vec<String>> = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "DOC_LIST" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                if clave.trim() == "catalogo_docs" {
                    let documentos: Vec<String> = valor
                        .trim()
                        .split(',')
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.trim().to_string())
                        .collect();
                    catalogo_docs = Some(documentos);
                }
            }
        }

        Some(Self {
            catalogo_docs: catalogo_docs?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "DOC_LIST\ncatalogo_docs:doc-1,doc-2\n";
        let resultado: EstadoCatalogoDocs = EstadoCatalogoDocs::deserializar(mensaje).unwrap();

        assert_eq!(resultado.catalogo_docs, vec!["doc-1", "doc-2"]);
    }

    #[test]
    fn obtiene_parametros_mensaje_catalogo_vacio() {
        let mensaje = "DOC_LIST\ncatalogo_docs:\n";
        let resultado: EstadoCatalogoDocs = EstadoCatalogoDocs::deserializar(mensaje).unwrap();

        assert_eq!(resultado.catalogo_docs, Vec::<String>::new());
    }
}
