pub mod documento;
pub mod documento_calculo;
pub mod documento_texto;
pub mod excepciones;
pub mod obtener_tipo_de_doc;
pub mod tipo_doc;

pub use documento::Documento;
pub use documento_calculo::{DOC_TYPE_CALCULO, DocumentoCalculo};
pub use documento_texto::{DOC_TYPE_TEXTO, DocumentoTexto};
pub use excepciones::{ErrorDeserializacionDocCalculo, ErrorDeserializacionDocTexto};
pub use obtener_tipo_de_doc::obtener_tipo_de_doc;
pub use tipo_doc::TipoDoc;
