use crate::documentos::TipoDoc;

pub struct CrearDoc {
    pub usuario: String,
    pub documento: String,
    pub tipo: TipoDoc,
}

impl CrearDoc {
    pub fn new(usuario: String, documento: String, tipo: TipoDoc) -> Self {
        Self {
            usuario,
            documento,
            tipo,
        }
    }

    pub fn serializar(&self) -> String {
        format!(
            "CREATE_DOC\nusuario:{}\ndocumento:{}\ntipo:{}\n",
            self.usuario, self.documento, self.tipo
        )
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario = None;
        let mut documento = None;
        let mut tipo = None;

        let mut lineas_mensaje = mensaje.lines();

        if lineas_mensaje.next()?.trim() != "CREATE_DOC" {
            return None;
        }

        for clave_valor in lineas_mensaje {
            if let Some((clave, valor)) = clave_valor.split_once(':') {
                match clave.trim() {
                    "usuario" => usuario = Some(valor.trim().to_string()),
                    "documento" => documento = Some(valor.trim().to_string()),
                    "tipo" => {
                        tipo = match valor.trim().to_lowercase().as_str() {
                            "texto" => Some(TipoDoc::Texto),
                            "calculo" => Some(TipoDoc::Calculo),
                            _ => None,
                        };
                    }
                    _ => {}
                }
            }
        }

        Some(CrearDoc {
            usuario: usuario?,
            documento: documento?,
            tipo: tipo?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "CREATE_DOC\nusuario:usuario-1\ndocumento:doc-prueba\ntipo:calculo";

        let resultado: CrearDoc = CrearDoc::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
        assert_eq!(resultado.documento, "doc-prueba");
        assert_eq!(resultado.tipo, TipoDoc::Calculo);
    }
}
