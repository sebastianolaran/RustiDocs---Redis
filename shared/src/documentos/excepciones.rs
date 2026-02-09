use std::fmt::{self, Display, Result};

#[derive(Debug, PartialEq)]
pub enum ErrorDeserializacionDocTexto {
    TipoDeDocumentoInvalido,
    HeaderTipoDeDocNoEncontrado,
    HeaderCantidadLineasNoEncontrado,
    HeaderCantidadLineasInvalido,
    ParseCantidadLineas,
    FaltanLineas,
    LineaMalFormateada,
    ParseLongitudLinea,
    LongitudLineaInvalida,
}

impl Display for ErrorDeserializacionDocTexto {
    fn fmt(&self, f: &mut fmt::Formatter) -> Result {
        match self {
            ErrorDeserializacionDocTexto::TipoDeDocumentoInvalido => {
                write!(f, "El tipo de documento es invalido")
            }
            ErrorDeserializacionDocTexto::HeaderTipoDeDocNoEncontrado => {
                write!(f, "No se encontro el header de tipo de contenido")
            }
            ErrorDeserializacionDocTexto::HeaderCantidadLineasNoEncontrado => {
                write!(f, "No se encontro el header de cantidad de lineas")
            }
            ErrorDeserializacionDocTexto::HeaderCantidadLineasInvalido => {
                write!(f, "El header de cantidad de lineas es invalido")
            }
            ErrorDeserializacionDocTexto::ParseCantidadLineas => {
                write!(f, "Error al parsear cantidad de lineas")
            }
            ErrorDeserializacionDocTexto::FaltanLineas => {
                write!(f, "No se encontro la siguiente linea")
            }
            ErrorDeserializacionDocTexto::LineaMalFormateada => write!(f, "Linea mal formateada"),
            ErrorDeserializacionDocTexto::ParseLongitudLinea => {
                write!(f, "Error al parsear longitud de linea")
            }
            ErrorDeserializacionDocTexto::LongitudLineaInvalida => {
                write!(f, "La longitud de linea no coincide")
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum ErrorDeserializacionDocCalculo {
    TipoDeDocumentoInvalido,
    HeaderTipoDeDocNoEncontrado,
    HeaderCantidadFilasNoEncontrado,
    HeaderCantidadColumnasNoEncontrado,
    HeaderCantidadFilasInvalido,
    HeaderCantidadColumnasInvalido,
    ParseCantidadFilas,
    ParseCantidadColumnas,
    FaltanFilas,
    FilaMalFormateada,
    ParseLongitudCelda,
    LongitudCeldaInvalida,
}

impl Display for ErrorDeserializacionDocCalculo {
    fn fmt(&self, f: &mut fmt::Formatter) -> Result {
        match self {
            ErrorDeserializacionDocCalculo::TipoDeDocumentoInvalido => {
                write!(f, "El tipo de documento es invalido")
            }
            ErrorDeserializacionDocCalculo::HeaderTipoDeDocNoEncontrado => {
                write!(f, "No se encontro el header de tipo de contenido")
            }
            ErrorDeserializacionDocCalculo::HeaderCantidadFilasNoEncontrado => {
                write!(f, "No se encontro el header de cantidad de filas")
            }
            ErrorDeserializacionDocCalculo::HeaderCantidadColumnasNoEncontrado => {
                write!(f, "No se encontro el header de cantidad de columnas")
            }
            ErrorDeserializacionDocCalculo::HeaderCantidadFilasInvalido => {
                write!(f, "El header de cantidad de filas es invalido")
            }
            ErrorDeserializacionDocCalculo::HeaderCantidadColumnasInvalido => {
                write!(f, "El header de cantidad de columnas es invalido")
            }
            ErrorDeserializacionDocCalculo::ParseCantidadFilas => {
                write!(f, "Error al parsear cantidad de filas")
            }
            ErrorDeserializacionDocCalculo::ParseCantidadColumnas => {
                write!(f, "Error al parsear cantidad de columnas")
            }
            ErrorDeserializacionDocCalculo::FaltanFilas => {
                write!(f, "No se encontro la siguiente fila")
            }
            ErrorDeserializacionDocCalculo::FilaMalFormateada => write!(f, "Fila mal formateada"),
            ErrorDeserializacionDocCalculo::ParseLongitudCelda => {
                write!(f, "Error al parsear longitud de celda")
            }
            ErrorDeserializacionDocCalculo::LongitudCeldaInvalida => {
                write!(f, "La longitud de celda no coincide")
            }
        }
    }
}
