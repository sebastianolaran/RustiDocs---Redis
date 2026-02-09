// ────────────────────────────────────────────────────────────────
//  MÓDULO: estado
//
//  • Contiene únicamente “datos tontos” (structs y enums).
//  • No hay llamadas de red ni de UI, por lo que se puede testear
//    con cargo test sin levantar ventanas ni sockets.
// ────────────────────────────────────────────────────────────────
use shared::documentos::{DocumentoCalculo, DocumentoTexto};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
pub enum DocumentType {
    Text,
    Spreadsheet,
}

/// En qué pantalla está la app
#[derive(Clone)]
pub enum Screen {
    Login,
    DocumentList,
    DocumentEditor { name: String, kind: DocumentType },
}

/// Estructura global con TODO lo que la UI necesita dibujar.
/// Si la app tuviera 2–3 “stores” más finas podrías fragmentarlo, pero
/// para este demo un solo struct es suficiente.
pub struct FrontState {
    pub user: String,
    pub status: String,
    pub filtro: Option<DocumentType>,

    //  Datos de negocio
    pub catalogo: Vec<String>,
    pub colaboradores: Vec<String>,
    pub doc_texto: Option<DocumentoTexto>,
    pub doc_calc: Option<DocumentoCalculo>,

    //  Navegación
    pub screen: Screen,

    //  Campos estado documentos
    pub doc_nuevo: bool,
    pub pendientes_texto: HashSet<usize>,
    pub pendientes_calc: HashMap<(usize, usize), String>,
}

impl FrontState {
    pub fn new() -> Self {
        Self {
            user: "anon".into(),
            status: "Desconectado".into(),
            filtro: None,

            catalogo: Vec::new(),
            colaboradores: Vec::new(),
            doc_texto: None,
            doc_calc: None,

            screen: Screen::Login,
            doc_nuevo: false,
            pendientes_texto: HashSet::new(),
            pendientes_calc: HashMap::new(),
        }
    }
}
