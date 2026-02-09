use shared::documentos::Documento;
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

pub struct GestorDocumentos {
    listado_documentos: HashMap<String, Option<Documento>>,
    usuarios_editando_documento: HashMap<String, HashSet<String>>,
}

impl GestorDocumentos {
    pub fn new() -> Self {
        GestorDocumentos {
            listado_documentos: HashMap::new(),
            usuarios_editando_documento: HashMap::new(),
        }
    }

    pub fn agregar_documento(&mut self, nombre: &String, documento: Option<Documento>) {
        self.listado_documentos
            .insert(nombre.to_string(), documento);
    }

    pub fn listar_documentos(&self) -> Vec<&String> {
        self.listado_documentos.keys().collect()
    }

    pub fn obtener_documento(&self, nombre: &str) -> Option<&Documento> {
        self.listado_documentos.get(nombre)?.as_ref()
    }

    pub fn modificar_documento_texto(
        &mut self,
        nombre: &String,
        indice_linea: usize,
        contenido: String,
    ) {
        if let Some(Some(Documento::Texto(documento_texto))) =
            self.listado_documentos.get_mut(nombre)
        {
            match indice_linea.cmp(&documento_texto.lineas.len()) {
                Ordering::Less => {
                    documento_texto.lineas[indice_linea] = contenido;
                }
                Ordering::Greater => {
                    while documento_texto.lineas.len() < indice_linea {
                        documento_texto.lineas.push(String::new());
                    }
                    documento_texto.lineas.push(contenido);
                }
                Ordering::Equal => {
                    documento_texto.lineas.push(contenido);
                }
            }
        } else {
            println!("ERROR: Documento no encontrado o no es de tipo texto");
        }
    }

    pub fn modificar_celda_documento_calculo(
        &mut self,
        nombre: &String,
        indice_fila: usize,
        indice_columna: usize,
        contenido: String,
    ) {
        if let Some(Some(Documento::Calculo(documento_calculo))) =
            self.listado_documentos.get_mut(nombre)
        {
            if indice_fila < documento_calculo.filas.len() {
                let fila = &mut documento_calculo.filas[indice_fila];
                if indice_columna < fila.len() {
                    fila[indice_columna] = contenido;
                }
            }
        } else {
            println!("ERROR: Documento no encontrado o no es de tipo calculo");
        }
    }

    pub fn agregar_usuario_editando_documento(&mut self, usuario: &str, documento: &str) {
        self.usuarios_editando_documento
            .entry(documento.to_string())
            .or_default()
            .insert(usuario.to_string());
    }

    pub fn remover_usuario_editando_documento(&mut self, usuario: &str, documento: &str) {
        if let Some(usuarios) = self.usuarios_editando_documento.get_mut(documento) {
            usuarios.remove(usuario);
            if usuarios.is_empty() {
                self.usuarios_editando_documento.remove(documento);
            }
        }
    }

    pub fn listar_usuarios_editando_documento(&self, documento: &str) -> Vec<&String> {
        self.usuarios_editando_documento
            .get(documento)
            .map(|usuarios| usuarios.iter().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::documentos::{Documento, DocumentoCalculo, DocumentoTexto};

    #[test]
    fn agrega_documento() {
        let mut gestor: GestorDocumentos = GestorDocumentos::new();

        let doc = Documento::Texto(DocumentoTexto {
            lineas: vec!["linea1".to_string()],
        });

        gestor.agregar_documento(&"doc-prueba".to_string(), Some(doc));

        assert!(gestor.listado_documentos.contains_key("doc-prueba"));
    }

    #[test]
    fn obtiene_documento() {
        let mut gestor = GestorDocumentos::new();

        let doc = Documento::Texto(DocumentoTexto {
            lineas: vec!["linea1".to_string()],
        });

        gestor.agregar_documento(&"doc-prueba".to_string(), Some(doc));

        let resultado: Option<&Documento> = gestor.obtener_documento("doc-prueba");
        assert!(resultado.is_some());
    }

    #[test]
    fn obtiene_documento_no_existente() {
        let gestor = GestorDocumentos::new();

        let resultado: Option<&Documento> = gestor.obtener_documento("doc-prueba");
        assert!(resultado.is_none());
    }

    #[test]
    fn modifica_documento_texto() {
        let mut gestor = GestorDocumentos::new();

        gestor.agregar_documento(
            &"doc-prueba".to_string(),
            Some(Documento::Texto(DocumentoTexto {
                lineas: vec!["linea1".to_string(), "linea2".to_string()],
            })),
        );

        gestor.modificar_documento_texto(
            &"doc-prueba".to_string(),
            0,
            "linea1 modificada".to_string(),
        );

        let documento = gestor
            .obtener_documento("doc-prueba")
            .expect("Documento no encontrado");

        let documento_texto = match documento {
            Documento::Texto(doc) => doc,
            _ => panic!("Documento no es de tipo texto"),
        };

        assert_eq!(documento_texto.lineas[0], "linea1 modificada");
        assert_eq!(documento_texto.lineas[1], "linea2");
    }

    #[test]
    fn modifica_documento_calculo() {
        let mut gestor = GestorDocumentos::new();

        gestor.agregar_documento(
            &"doc-prueba".to_string(),
            Some(Documento::Calculo(DocumentoCalculo {
                filas: vec![
                    vec!["fila1col1".to_string(), "fila1col2".to_string()],
                    vec!["fila2col1".to_string(), "fila2col2".to_string()],
                ],
            })),
        );

        gestor.modificar_celda_documento_calculo(
            &"doc-prueba".to_string(),
            1,
            0,
            "fila2col1 modificada".to_string(),
        );

        let documento = gestor
            .obtener_documento("doc-prueba")
            .expect("Documento no encontrado");

        let documento_calculo = match documento {
            Documento::Calculo(doc) => doc,
            _ => panic!("Documento no es de tipo calculo"),
        };

        assert_eq!(documento_calculo.filas[0][0], "fila1col1");
        assert_eq!(documento_calculo.filas[0][1], "fila1col2");
        assert_eq!(documento_calculo.filas[1][0], "fila2col1 modificada");
        assert_eq!(documento_calculo.filas[1][1], "fila2col2");
    }

    #[test]
    fn agrega_usuario_editando() {
        let mut gestor: GestorDocumentos = GestorDocumentos::new();
        gestor.agregar_usuario_editando_documento("usuario-1", "doc-prueba");

        let usuarios: Option<&HashSet<String>> =
            gestor.usuarios_editando_documento.get("doc-prueba");
        assert!(usuarios.is_some());
        assert!(usuarios.unwrap().contains("usuario-1"));
    }

    #[test]
    fn remueve_usuario_editando() {
        let mut gestor: GestorDocumentos = GestorDocumentos::new();
        gestor.agregar_usuario_editando_documento("usuario-1", "doc-prueba");
        gestor.remover_usuario_editando_documento("usuario-1", "doc-prueba");

        assert!(
            !gestor
                .usuarios_editando_documento
                .contains_key("doc-prueba")
        );
    }

    #[test]
    fn multiples_usuarios_editando() {
        let mut gestor: GestorDocumentos = GestorDocumentos::new();
        gestor.agregar_usuario_editando_documento("usuario-1", "doc-prueba");
        gestor.agregar_usuario_editando_documento("usuario-2", "doc-prueba");

        assert_eq!(
            gestor
                .usuarios_editando_documento
                .get("doc-prueba")
                .unwrap()
                .len(),
            2
        );

        gestor.remover_usuario_editando_documento("usuario-1", "doc-prueba");

        let usuarios_restantes: &HashSet<String> = gestor
            .usuarios_editando_documento
            .get("doc-prueba")
            .unwrap();
        assert_eq!(usuarios_restantes.len(), 1);
        assert!(usuarios_restantes.contains("usuario-2"));
    }

    #[test]
    fn lista_usuarios_editando_doc() {
        let mut gestor: GestorDocumentos = GestorDocumentos::new();
        gestor.agregar_usuario_editando_documento("usuario-1", "doc-prueba");
        gestor.agregar_usuario_editando_documento("usuario-2", "doc-prueba");

        let usuarios_editando: Vec<&String> =
            gestor.listar_usuarios_editando_documento("doc-prueba");
        assert_eq!(usuarios_editando.len(), 2);
    }

    #[test]
    fn lista_documentos() {
        let mut gestor: GestorDocumentos = GestorDocumentos::new();

        let doc = Documento::Texto(DocumentoTexto {
            lineas: vec!["linea1".to_string()],
        });

        gestor.agregar_documento(&"doc-prueba".to_string(), Some(doc));

        assert_eq!(gestor.listar_documentos(), vec!["doc-prueba"])
    }
}
