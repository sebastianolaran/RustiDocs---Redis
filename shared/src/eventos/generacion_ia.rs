/// Evento para pedirle al microservicio de IA que genere o edite texto,
/// usando un prompt + un fragmento seleccionado del documento.
pub struct SolicitarGeneracionIA {
    pub documento_id: String,
    pub usuario: String,
    pub prompt: String,
    pub texto_seleccionado: String,
}

impl SolicitarGeneracionIA {
    pub fn new(
        documento_id: String,
        usuario: String,
        prompt: String,
        texto_seleccionado: String,
    ) -> Self {
        Self {
            documento_id,
            usuario,
            prompt,
            texto_seleccionado,
        }
    }

    pub fn serializar(&self) -> String {
        let sel = self.texto_seleccionado.replace('\n', "\\n");

        format!(
            "GENERATE_PROMPT\n\
            documento_id:{}\n\
            usuario:{}\n\
            prompt:{}\n\
            texto_seleccionado:{}\n",
            self.documento_id,
            self.usuario,
            self.prompt.replace('\n', "\\n"),
            sel,
        )
    }

    pub fn deserializar(mensaje: &str) -> Option<Self> {
        let mut documento_id = None;
        let mut usuario = None;
        let mut prompt = None;
        let mut texto_seleccionado = None;

        let mut lines = mensaje.lines();
        if lines.next()? != "GENERATE_PROMPT" {
            return None;
        }

        for l in lines {
            if let Some((k, v)) = l.split_once(':') {
                let v_unescaped = v.replace("\\n", "\n");
                match k.trim() {
                    "documento_id" => documento_id = Some(v_unescaped.clone()),
                    "usuario" => usuario = Some(v_unescaped.clone()),
                    "prompt" => prompt = Some(v_unescaped.clone()),
                    "texto_seleccionado" => texto_seleccionado = Some(v_unescaped.clone()),
                    _ => {}
                }
            }
        }

        Some(SolicitarGeneracionIA {
            documento_id: documento_id?,
            usuario: usuario?,
            prompt: prompt?,
            texto_seleccionado: texto_seleccionado?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SolicitarGeneracionIA;

    #[test]
    fn test_new_sets_fields_correctly() {
        let documento_id = String::from("doc123");
        let usuario = String::from("user456");
        let prompt = String::from("Este es un prompt");
        let texto_sel = String::from("Texto seleccionado");

        let solicitud = SolicitarGeneracionIA::new(
            documento_id.clone(),
            usuario.clone(),
            prompt.clone(),
            texto_sel.clone(),
        );

        assert_eq!(solicitud.documento_id, documento_id);
        assert_eq!(solicitud.usuario, usuario);
        assert_eq!(solicitud.prompt, prompt);
        assert_eq!(solicitud.texto_seleccionado, texto_sel);
    }

    #[test]
    fn test_serializar_with_selection() {
        let solicitud = SolicitarGeneracionIA {
            documento_id: String::from("doc123"),
            usuario: String::from("user456"),
            prompt: String::from("Line1\nLine2"),
            texto_seleccionado: String::from("SelLine1\nSelLine2"),
        };
        let output = solicitud.serializar();

        let expected = concat!(
            "GENERATE_PROMPT\n",
            "documento_id:doc123\n",
            "usuario:user456\n",
            "prompt:Line1\\nLine2\n",
            "texto_seleccionado:SelLine1\\nSelLine2\n"
        );
        assert_eq!(output, expected);
    }

    #[test]
    fn test_deserializar_with_selection() {
        let mensaje = concat!(
            "GENERATE_PROMPT\n",
            "documento_id:doc123\n",
            "usuario:user456\n",
            "prompt:Line1\\nLine2\n",
            "linea:3\n",
            "texto_seleccionado:SelLine1\\nSelLine2\n"
        );
        let solicitud = SolicitarGeneracionIA::deserializar(mensaje).expect("Should parse");

        assert_eq!(solicitud.documento_id, "doc123");
        assert_eq!(solicitud.usuario, "user456");
        assert_eq!(solicitud.prompt, "Line1\nLine2");
        assert_eq!(
            solicitud.texto_seleccionado,
            String::from("SelLine1\nSelLine2")
        );
    }

    #[test]
    fn test_roundtrip_serialization_deserialization() {
        let original = SolicitarGeneracionIA::new(
            String::from("docXYZ"),
            String::from("userABC"),
            String::from("Un prompt con\nvarias líneas"),
            String::from("Selección con\nvarias líneas"),
        );
        let serialized = original.serializar();
        let parsed = SolicitarGeneracionIA::deserializar(&serialized).expect("Roundtrip failed");

        assert_eq!(parsed.documento_id, original.documento_id);
        assert_eq!(parsed.usuario, original.usuario);
        assert_eq!(parsed.prompt, original.prompt);
        assert_eq!(parsed.texto_seleccionado, original.texto_seleccionado);
    }
}
