use std::fmt::{self, Display, Result};

#[derive(Debug, PartialEq)]
pub enum ExcepcionRESP {
    CadenaVacia,
    TipoDeDatoRESPInvalido,
    SimpleErrorFormato,
    BulkStringFormato,
    ArrayFormato,
    NullFormato,
    ParsearEntero,
    CRLFNoEncontrado,
    CadenaIncompleta,
}

impl Display for ExcepcionRESP {
    fn fmt(&self, f: &mut fmt::Formatter) -> Result {
        match self {
            ExcepcionRESP::CadenaVacia => write!(f, "La cadena RESP esta vacia"),
            ExcepcionRESP::TipoDeDatoRESPInvalido => write!(f, "Tipo de dato RESP invalido"),
            ExcepcionRESP::SimpleErrorFormato => write!(f, "Simple error mal formateado"),
            ExcepcionRESP::BulkStringFormato => write!(f, "Bulk string mal formateado"),
            ExcepcionRESP::ArrayFormato => write!(f, "Array mal formateado"),
            ExcepcionRESP::NullFormato => write!(f, "Null mal formateado"),
            ExcepcionRESP::ParsearEntero => write!(f, "Error al parsear entero"),
            ExcepcionRESP::CRLFNoEncontrado => write!(f, "CRLF no encontrado"),
            ExcepcionRESP::CadenaIncompleta => write!(f, "Cadena incompleta"),
        }
    }
}
