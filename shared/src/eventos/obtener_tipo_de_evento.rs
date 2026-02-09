pub fn obtener_tipo_evento(mensaje: &str) -> Option<&str> {
    mensaje.lines().next().map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obtiene_parametros_mensaje() {
        let mensaje = "CREATE_DOC\nusuario:usuario-1\ndocumento:doc-prueba\ntipo:calculo";
        assert_eq!(obtener_tipo_evento(mensaje), Some("CREATE_DOC"));
    }
}
