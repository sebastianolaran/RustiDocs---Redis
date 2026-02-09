#[derive(Debug)]
pub struct EditarDocCalculo {
    pub usuario: String,
    pub ediciones: Vec<(usize, usize, String)>,
}

impl EditarDocCalculo {
    pub fn new(usuario: String, ediciones: Vec<(usize, usize, String)>) -> Self {
        Self { usuario, ediciones }
    }

    pub fn serializar(&self) -> String {
        let mut mensaje = format!("EDIT_CELL\nusuario:{}\n", self.usuario);
        for (fila, columna, contenido) in &self.ediciones {
            mensaje.push_str(&format!(
                "fila:{fila}\ncolumna:{columna}\ncontenido:{contenido}\n",
            ));
        }
        mensaje
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario: Option<String> = None;
        let mut ediciones: Vec<(usize, usize, String)> = Vec::new();

        let mut lineas = mensaje.lines();

        if lineas.next()?.trim() != "EDIT_CELL" {
            return None;
        }

        while let Some(linea) = lineas.next() {
            let (clave, valor) = linea.split_once(':')?;
            match clave.trim() {
                "usuario" => usuario = Some(valor.trim().to_string()),
                "fila" => {
                    let fila = valor.trim().parse::<usize>().ok()?;

                    let (clave_col, valor_col) = lineas.next()?.split_once(':')?;
                    if clave_col.trim() != "columna" {
                        return None;
                    }
                    let columna = valor_col.trim().parse::<usize>().ok()?;

                    let (clave_contenido, valor_contenido) = lineas.next()?.split_once(':')?;
                    if clave_contenido.trim() != "contenido" {
                        return None;
                    }
                    ediciones.push((fila, columna, valor_contenido.trim().to_string()));
                }
                _ => {}
            }
        }

        Some(EditarDocCalculo {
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
            "EDIT_CELL\nusuario:usuario-1\nfila:1\ncolumna:1\ncontenido:contenido fila1col1\n";

        let resultado: EditarDocCalculo = EditarDocCalculo::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
        assert_eq!(
            resultado.ediciones,
            vec![(1, 1, "contenido fila1col1".to_string())]
        );
    }

    #[test]
    fn obtiene_parametros_mensaje_multiples_ediciones() {
        let mensaje = "EDIT_CELL\nusuario:usuario-1\nfila:1\ncolumna:1\ncontenido:contenido fila1col1\nfila:1\ncolumna:2\ncontenido:contenido fila1col2\n";

        let resultado: EditarDocCalculo = EditarDocCalculo::deserializar(mensaje).unwrap();

        assert_eq!(resultado.usuario, "usuario-1");
        assert_eq!(
            resultado.ediciones,
            vec![
                (1, 1, "contenido fila1col1".to_string()),
                (1, 2, "contenido fila1col2".to_string())
            ]
        );
    }
}
