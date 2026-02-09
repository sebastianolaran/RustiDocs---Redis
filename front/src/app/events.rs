// ────────────────────────────────────────────────────────────────
//  MÓDULO: events
//
//  • Define enum EventIn (del servidor) y EventOut (hacia servidor)
//  • Contiene TODA la lógica de (de)serialización de payloads.
//  • Cambia la API de microservicio? Sólo tocas este archivo.
// ────────────────────────────────────────────────────────────────

use std::collections::HashMap;

use shared::{
    documentos::{DocumentoCalculo, DocumentoTexto, TipoDoc, obtener_tipo_de_doc},
    eventos::{
        CambioEstadoDoc, CrearDoc, EditarDocCalculo, EditarDocTexto, EstadoCatalogoDocs,
        EventoLogin, NuevoUsuarioEditando, UsuarioConectadoDoc, UsuarioDesconectadoDoc,
        UsuarioEditandoAbandona, obtener_tipo_evento,
    },
};

#[derive(Debug)]
pub enum EventIn {
    Catalog(Vec<String>),
    DocTexto(DocumentoTexto),
    DocCalc(DocumentoCalculo),
    Colabs(Vec<String>),
    DocYColabs {
        texto: Option<DocumentoTexto>,
        calc: Option<DocumentoCalculo>,
        colabs: Vec<String>,
    },
}

#[derive(Debug)]
pub enum EventOut {
    Login {
        user: String,
    },
    NewDoc {
        user: String,
        name: String,
        typ: TipoDoc,
    },
    JoinDoc {
        user: String,
        doc: String,
    },
    LeaveDoc {
        user: String,
        doc: String,
    },
    EditText {
        user: String,
        doc: String,
        ediciones: Vec<(usize, String)>,
    },
    EditCalc {
        user: String,
        doc: String,
        ediciones: Vec<(usize, usize, String)>,
    },
}

// Serialización de eventos hacia el servidor
impl EventOut {
    pub fn into_publish(self) -> (String, String) {
        use EventOut::*;
        match self {
            Login { user } => (
                "catalogo-docs".into(),
                EventoLogin { usuario: user }.serializar(),
            ),

            NewDoc { user, name, typ } => (
                "catalogo-docs".into(),
                CrearDoc {
                    usuario: user,
                    documento: name,
                    tipo: typ,
                }
                .serializar(),
            ),

            JoinDoc { user, doc } => (doc, UsuarioConectadoDoc { usuario: user }.serializar()),

            LeaveDoc { user, doc } => (doc, UsuarioDesconectadoDoc { usuario: user }.serializar()),

            EditText {
                user,
                doc,
                ediciones,
            } => (
                doc,
                EditarDocTexto {
                    usuario: user,
                    ediciones,
                }
                .serializar(),
            ),

            EditCalc {
                user,
                doc,
                ediciones,
            } => (
                doc,
                EditarDocCalculo {
                    usuario: user,
                    ediciones,
                }
                .serializar(),
            ),
        }
    }

    pub fn edits_calc(
        user: &str,
        doc: &str,
        map: &HashMap<(usize, usize), String>,
    ) -> Vec<EventOut> {
        if map.is_empty() {
            return vec![];
        }
        let mut ediciones = Vec::new();
        for (&(row, col), val) in map {
            ediciones.push((row, col, val.clone()));
        }
        vec![EventOut::EditCalc {
            user: user.into(),
            doc: doc.into(),
            ediciones,
        }]
    }
}

//Serialización de eventos desde el servidor
pub fn parse_payload(p: &str) -> Option<EventIn> {
    match obtener_tipo_evento(p)? {
        "DOC_LIST" => Some(EventIn::Catalog(
            EstadoCatalogoDocs::deserializar(p)?.catalogo_docs,
        )),

        "DOC_STATE_CHANGE" => {
            let e = CambioEstadoDoc::deserializar(p)?;
            match obtener_tipo_de_doc(e.nuevo_estado.clone())? {
                TipoDoc::Texto => Some(EventIn::DocTexto(
                    DocumentoTexto::deserializar(&e.nuevo_estado).ok()?,
                )),
                TipoDoc::Calculo => Some(EventIn::DocCalc(
                    DocumentoCalculo::deserializar(&e.nuevo_estado).ok()?,
                )),
            }
        }

        "NEW_USER_JOIN" => {
            let e = NuevoUsuarioEditando::deserializar(p)?;
            println!("[EVENTS] Nuevo usuario editando: {:?}", e);
            match obtener_tipo_de_doc(e.contenido.clone())? {
                TipoDoc::Texto => Some(EventIn::DocYColabs {
                    texto: Some(DocumentoTexto::deserializar(&e.contenido).ok()?),
                    calc: None,
                    colabs: e.usuarios_editando,
                }),
                TipoDoc::Calculo => Some(EventIn::DocYColabs {
                    texto: None,
                    calc: Some(DocumentoCalculo::deserializar(&e.contenido).ok()?),
                    colabs: e.usuarios_editando,
                }),
            }
        }

        "USER_LEAVE" => Some(EventIn::Colabs(
            UsuarioEditandoAbandona::deserializar(p)?.usuarios_editando,
        )),

        _ => None,
    }
}
