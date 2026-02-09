use super::{DOC_TYPE_CALCULO, DOC_TYPE_TEXTO, TipoDoc};

pub fn obtener_tipo_de_doc(doc_serializado: String) -> Option<TipoDoc> {
    let header_tipo_doc = doc_serializado.lines().next()?;

    match header_tipo_doc.trim() {
        DOC_TYPE_TEXTO => Some(TipoDoc::Texto),
        DOC_TYPE_CALCULO => Some(TipoDoc::Calculo),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retorna_tipo_doc_texto() {
        let doc_serializado: String = "doc-type:texto\nlineas:1\n4:Test".to_string();
        let tipo: Option<TipoDoc> = obtener_tipo_de_doc(doc_serializado);
        assert_eq!(tipo, Some(TipoDoc::Texto));
    }

    #[test]
    fn retorna_tipo_doc_calculo() {
        let doc_serializado = "doc-type:calculo\nfilas:1\ncolumnas:1\n4:Test".to_string();
        let tipo: Option<TipoDoc> = obtener_tipo_de_doc(doc_serializado);
        assert_eq!(tipo, Some(TipoDoc::Calculo));
    }

    #[test]
    fn retorna_none_para_tipo_doc_invalido() {
        let input: String = "doc-type:otro\n".to_string();
        let tipo: Option<TipoDoc> = obtener_tipo_de_doc(input);
        assert_eq!(tipo, None);
    }

    #[test]
    fn retorna_none_para_string_invalido() {
        let input: String = "test".to_string();
        let tipo: Option<TipoDoc> = obtener_tipo_de_doc(input);
        assert_eq!(tipo, None);
    }
}
