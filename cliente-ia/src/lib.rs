use reqwest::blocking::Client;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use std::io::Read;

pub struct ClienteIA {
    api_key: String,
}

impl ClienteIA {
    pub fn new(api_key: Option<&str>) -> Result<Self, String> {
        let clave = match api_key {
            Some(k) => k.to_string(),
            None => std::env::var("GEMINI_API_KEY").map_err(|_| {
                "No se encontró la API key en el entorno (GEMINI_API_KEY)".to_string()
            })?,
        };
        Ok(Self { api_key: clave })
    }

    pub fn llamar_a_gemini(&self, prompt: &str, contexto: &str) -> Result<String, String> {
        let prompt_completo = format!(
            "Contexto: {}\n\nPrompt: {} \n\n Instrucciones: Respondé con una sola opción, de forma breve y directa. Utilizar el contexto en caso de que este. No expliques ni agregues alternativas.",
            contexto, prompt
        );

        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key={}",
            self.api_key
        );

        let payload = format!(
            r#"{{"contents":[{{"parts":[{{"text":"{}"}}]}}]}}"#,
            Self::escape_json(&prompt_completo)
        );

        let client = Client::new();
        let mut headers = HeaderMap::new();

        let content_type = "application/json"
            .parse::<HeaderValue>()
            .map_err(|_| "Error al parsear content-type".to_string())?;

        headers.insert(CONTENT_TYPE, content_type);

        println!("[CLIENTE-IA]: Enviando prompt {}", prompt_completo);
        let response_result = client.post(&url).headers(headers).body(payload).send();
        println!("[CLIENTE-IA]: Respuesta prompt {}", prompt_completo);
        match response_result {
            Ok(mut res) => {
                let mut body = String::new();
                if res.read_to_string(&mut body).is_ok() {
                    match Self::extraer_texto_de_respuesta(&body) {
                        Some(texto) => Ok(texto),
                        None => {
                            println!(
                                "[CLIENTE-IA]: Falló la respuesta de gemini para el prompt: {}",
                                prompt_completo
                            );
                            Err("No se pudo interpretar la respuesta de Gemini".into())
                        }
                    }
                } else {
                    Err("Error al leer el cuerpo de la respuesta".into())
                }
            }
            Err(e) => Err(format!("Error al enviar request: {e}")),
        }
    }

    /// Escapa comillas y caracteres especiales para el JSON
    fn escape_json(input: &str) -> String {
        input.replace('\"', "\\\"").replace('\n', "\\n")
    }

    /// Extrae el texto de la primera respuesta de Gemini
    fn extraer_texto_de_respuesta(body: &str) -> Option<String> {
        let text_key = "\"text\"";
        let parts_index = body.find("\"parts\"")?;
        let search_slice = &body[parts_index..];

        let key_index = search_slice.find(text_key)? + parts_index;

        let colon_index = body[key_index..].find(':')? + key_index;

        // saltar espacios y encontrar comilla inicial
        let mut quote_index = colon_index;
        while let Some(c) = body.chars().nth(quote_index) {
            if c == '"' {
                quote_index += 1;
                break;
            }
            quote_index += 1;
        }

        // ahora capturar caracteres hasta encontrar una comilla no escapada
        let mut result = String::new();
        let chars = body[quote_index..].chars();
        let mut prev_char = '\0';
        for c in chars {
            if c == '"' && prev_char != '\\' {
                break;
            }
            result.push(c);
            prev_char = c;
        }

        Some(
            result
                .replace("\\n", "\n")
                .replace("\\\"", "\"")
                .replace("\\\\", "\\"),
        )
    }
}
