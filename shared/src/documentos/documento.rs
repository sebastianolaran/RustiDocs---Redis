use super::{DocumentoCalculo, DocumentoTexto};

#[derive(Debug)]
pub enum Documento {
    Calculo(DocumentoCalculo),
    Texto(DocumentoTexto),
}
