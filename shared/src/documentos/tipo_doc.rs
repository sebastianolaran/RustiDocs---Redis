use std::fmt::{self, Display, Result};

#[derive(Debug, PartialEq)]
pub enum TipoDoc {
    Texto,
    Calculo,
}

impl Display for TipoDoc {
    fn fmt(&self, f: &mut fmt::Formatter) -> Result {
        let tipo_str = match self {
            TipoDoc::Texto => "texto",
            TipoDoc::Calculo => "calculo",
        };
        write!(f, "{tipo_str}")
    }
}
