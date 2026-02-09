/// Evento que publica el microservicio de IA con la respuesta.
/// Incluye usuario, prompt original,
/// texto seleccionado  y respuesta generada.
pub struct RespuestaGeneracionIA {
    pub usuario: String,
    pub prompt: String,
    pub texto_seleccionado: String,
    pub texto_respuesta: String,
}

impl RespuestaGeneracionIA {
    /// Crea una nueva respuesta con todos los campos.
    pub fn new(
        usuario: String,
        prompt: String,
        texto_seleccionado: String,
        texto_respuesta: String,
    ) -> Self {
        Self {
            usuario,
            prompt,
            texto_seleccionado,
            texto_respuesta,
        }
    }

    /// Serializa escapando saltos de línea internos.
    pub fn serializar(&self) -> String {
        let sel = self.texto_seleccionado.replace('\n', "\\n");
        format!(
            "RESPUESTA_IA\n\
            usuario:{}\n\
            prompt:{}\n\
            texto_seleccionado:{}\n\
            texto_respuesta:{}\n",
            self.usuario,
            self.prompt.replace('\n', "\\n"),
            sel,
            self.texto_respuesta.replace('\n', "\\n"),
        )
    }

    /// Deserializa; falla si falta algún campo obligatorio.
    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut usuario = None;
        let mut prompt = None;
        let mut texto_seleccionado = None;
        let mut texto_respuesta = None;

        let mut lines = mensaje.lines();
        if lines.next()? != "RESPUESTA_IA" {
            return None;
        }

        for line in lines {
            if let Some((key, value)) = line.split_once(':') {
                let value = value.replace("\\n", "\n");
                match key.trim() {
                    "usuario" => usuario = Some(value.to_string()),
                    "prompt" => prompt = Some(value.to_string()),
                    "texto_seleccionado" => texto_seleccionado = Some(value.to_string()),
                    "texto_respuesta" => texto_respuesta = Some(value.to_string()),
                    _ => {}
                }
            }
        }

        Some(RespuestaGeneracionIA {
            usuario: usuario?,
            prompt: prompt?,
            texto_seleccionado: texto_seleccionado?,
            texto_respuesta: texto_respuesta?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RespuestaGeneracionIA;

    #[test]
    fn test_new_sets_fields_correctly() {
        let r = RespuestaGeneracionIA::new("userA".into(), "p1".into(), "sel".into(), "t1".into());
        assert_eq!(r.usuario, "userA");
        assert_eq!(r.prompt, "p1");
        assert_eq!(r.texto_seleccionado, "sel");
        assert_eq!(r.texto_respuesta, "t1");
    }

    #[test]
    fn test_serializar_with_selection() {
        let r = RespuestaGeneracionIA::new(
            "usr".into(),
            "pr\nompt".into(),
            "sel\ntext".into(),
            "out\nresp".into(),
        );
        let out = r.serializar();
        let expected = concat!(
            "RESPUESTA_IA\n",
            "usuario:usr\n",
            "prompt:pr\\nompt\n",
            "texto_seleccionado:sel\\ntext\n",
            "texto_respuesta:out\\nresp\n"
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn test_deserializar_full() {
        let msg = concat!(
            "RESPUESTA_IA\n",
            "usuario:u\n",
            "prompt:P\\nQ\n",
            "texto_seleccionado:S\\nE\n",
            "texto_respuesta:R\\nX\n"
        );
        let p = RespuestaGeneracionIA::deserializar(msg).unwrap();
        assert_eq!(p.usuario, "u");
        assert_eq!(p.prompt, "P\nQ");
        assert_eq!(p.texto_seleccionado, "S\nE");
        assert_eq!(p.texto_respuesta, "R\nX");
    }

    #[test]
    fn test_deserializar_missing_resp() {
        let bad = concat!(
            "RESPUESTA_IA\n",
            "usuario:u\n",
            "prompt:p\n",
            "texto_seleccionado:s\n"
        );
        assert!(RespuestaGeneracionIA::deserializar(bad).is_none());
    }

    #[test]
    fn test_roundtrip() {
        let orig =
            RespuestaGeneracionIA::new("usr".into(), "p\n".into(), "sel".into(), "res".into());
        let got = RespuestaGeneracionIA::deserializar(&orig.serializar()).unwrap();
        assert_eq!(got.usuario, orig.usuario);
        assert_eq!(got.prompt, orig.prompt);
        assert_eq!(got.texto_seleccionado, orig.texto_seleccionado);
        assert_eq!(got.texto_respuesta, orig.texto_respuesta);
    }
}
