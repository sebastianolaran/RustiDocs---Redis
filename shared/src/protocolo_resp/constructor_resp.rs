use super::{ExcepcionRESP, ValorRESP};

const CRLF: &str = "\r\n";
const NULL_RESP: &str = "_\r\n";

pub struct ConstructorRESP;

impl ConstructorRESP {
    pub fn valor_resp_a_string(valor: &ValorRESP) -> String {
        match valor {
            ValorRESP::SimpleString(s) => Self::crear_simple_string(s),
            ValorRESP::SimpleError(prefijo_error, mensaje_error) => {
                Self::crear_simple_error(prefijo_error, mensaje_error)
            }
            ValorRESP::Integer(i) => Self::crear_integer(*i),
            ValorRESP::BulkString(b) => Self::crear_bulk_string(b),
            ValorRESP::Array(arr) => Self::crear_array(arr),
            ValorRESP::Null => Self::crear_null(),
        }
    }

    pub fn string_a_valor_resp(string_resp: &str) -> Result<ValorRESP, ExcepcionRESP> {
        let primer_caracter: Option<char> = string_resp.chars().nth(0);

        if let Some(caracter) = primer_caracter {
            match caracter {
                '+' => Self::parsear_simple_string(string_resp),
                '-' => Self::parsear_simple_error(string_resp),
                ':' => Self::parsear_integer(string_resp),
                '$' => Self::parsear_bulk_string(string_resp),
                '*' => Self::parsear_array(string_resp),
                '_' => Self::parsear_null(string_resp),
                _ => Err(ExcepcionRESP::TipoDeDatoRESPInvalido),
            }
        } else {
            Err(ExcepcionRESP::CadenaVacia)
        }
    }

    pub fn parsear_fragmentado(cadena: &str) -> Result<(ValorRESP, usize), ExcepcionRESP> {
        if cadena.is_empty() {
            return Err(ExcepcionRESP::CadenaIncompleta);
        }

        let (valor_str, _resto) = ConstructorRESP::aislar_siguiente_valor(cadena)?;

        let valor = Self::string_a_valor_resp(&valor_str)?;
        Ok((valor, valor_str.len()))
    }

    pub fn error(mensaje: &str) -> ValorRESP {
        ValorRESP::SimpleError("ERR".to_string(), mensaje.to_string())
    }

    pub fn array(valores: &[ValorRESP]) -> ValorRESP {
        ValorRESP::Array(valores.to_vec())
    }

    fn crear_simple_string(valor: &str) -> String {
        format!("+{}{}", Self::quitar_crlf(valor), CRLF)
    }

    fn parsear_simple_string(valor: &str) -> Result<ValorRESP, ExcepcionRESP> {
        let sub_string: String = Self::quitar_prefijo_y_final(valor);
        Ok(ValorRESP::SimpleString(sub_string))
    }

    fn crear_simple_error(prefijo_error: &str, mensaje_error: &str) -> String {
        format!(
            "-{} {}{}",
            Self::quitar_crlf(prefijo_error),
            Self::quitar_crlf(mensaje_error),
            CRLF
        )
    }

    fn parsear_simple_error(valor: &str) -> Result<ValorRESP, ExcepcionRESP> {
        let sub_string: String = Self::quitar_prefijo_y_final(valor);
        let (prefijo_error, mensaje_error) = sub_string
            .split_once(' ')
            .ok_or(ExcepcionRESP::SimpleErrorFormato)?;
        Ok(ValorRESP::SimpleError(
            prefijo_error.to_string(),
            mensaje_error.to_string(),
        ))
    }

    fn crear_integer(valor: i64) -> String {
        format!(":{valor}{CRLF}")
    }

    fn parsear_integer(valor: &str) -> Result<ValorRESP, ExcepcionRESP> {
        let sub_string: String = Self::quitar_prefijo_y_final(valor);
        let numero: i64 = sub_string
            .parse::<i64>()
            .map_err(|_| ExcepcionRESP::ParsearEntero)?;
        Ok(ValorRESP::Integer(numero))
    }

    fn crear_bulk_string(valor: &String) -> String {
        format!("${}{}{}{}", valor.len(), CRLF, valor, CRLF)
    }

    fn parsear_bulk_string(valor: &str) -> Result<ValorRESP, ExcepcionRESP> {
        let mut sub_strings = valor.split(CRLF);
        let primer_sub_string: &str = sub_strings.next().ok_or(ExcepcionRESP::BulkStringFormato)?;

        let longitud_bulk_string_str: &str = &primer_sub_string[1..];
        let longitud_bulk_string: usize = longitud_bulk_string_str
            .parse()
            .map_err(|_| ExcepcionRESP::ParsearEntero)?;
        let contenido_bulk_string: &str =
            sub_strings.next().ok_or(ExcepcionRESP::BulkStringFormato)?;

        if contenido_bulk_string.len() != longitud_bulk_string {
            return Err(ExcepcionRESP::BulkStringFormato);
        }
        Ok(ValorRESP::BulkString(contenido_bulk_string.to_string()))
    }

    pub fn crear_array(valores: &[ValorRESP]) -> String {
        let mut array: String = format!("*{}{}", valores.len(), CRLF);
        for v in valores {
            array.push_str(&Self::valor_resp_a_string(v));
        }
        array
    }

    fn parsear_array(valor: &str) -> Result<ValorRESP, ExcepcionRESP> {
        let (prefijo_longitud_array, mut contenido_del_array) =
            valor.split_once(CRLF).ok_or(ExcepcionRESP::ArrayFormato)?;

        let cantidad_elementos_array: usize = prefijo_longitud_array[1..]
            .parse()
            .map_err(|_| ExcepcionRESP::ParsearEntero)?;

        let mut valores_resp: Vec<ValorRESP> = Vec::with_capacity(cantidad_elementos_array);

        for _ in 0..cantidad_elementos_array {
            let (siguiente_valor, valores_restantes) =
                Self::aislar_siguiente_valor(contenido_del_array)?;
            let valor: ValorRESP = Self::string_a_valor_resp(&siguiente_valor)?;
            valores_resp.push(valor);
            contenido_del_array = valores_restantes;
        }

        Ok(ValorRESP::Array(valores_resp))
    }

    pub fn aislar_siguiente_valor(
        valores_array_resp: &str,
    ) -> Result<(String, &str), ExcepcionRESP> {
        let primer_caracter: Option<char> = valores_array_resp.chars().nth(0);
        if let Some(caracter) = primer_caracter {
            match caracter {
                '+' | '-' | ':' => Self::aislar_simple_valor(valores_array_resp),
                '$' => Self::aislar_bulk_string(valores_array_resp),
                '*' => Self::aislar_array(valores_array_resp),
                '_' => Self::aislar_null(valores_array_resp),
                _ => Err(ExcepcionRESP::TipoDeDatoRESPInvalido),
            }
        } else {
            Err(ExcepcionRESP::CadenaVacia)
        }
    }

    fn aislar_simple_valor(valores_array_resp: &str) -> Result<(String, &str), ExcepcionRESP> {
        if let Some(pos) = valores_array_resp.find(CRLF) {
            let (valor, resto) = valores_array_resp.split_at(pos + CRLF.len());
            Ok((valor.to_string(), resto))
        } else {
            Err(ExcepcionRESP::CRLFNoEncontrado)
        }
    }

    fn aislar_bulk_string(valores_array_resp: &str) -> Result<(String, &str), ExcepcionRESP> {
        let mut sub_strings = valores_array_resp.splitn(3, CRLF);
        let prefijo_longitud_bulk_string: &str =
            sub_strings.next().ok_or(ExcepcionRESP::BulkStringFormato)?;
        let contenido_bulk_string: &str =
            sub_strings.next().ok_or(ExcepcionRESP::BulkStringFormato)?;

        // Verificar que la longitud calculada no exceda el tamaño del string
        let longitud_total_cadena: usize = prefijo_longitud_bulk_string.len()
            + CRLF.len()
            + contenido_bulk_string.len()
            + CRLF.len();

        if longitud_total_cadena > valores_array_resp.len() {
            return Err(ExcepcionRESP::BulkStringFormato);
        }

        Ok((
            valores_array_resp[..longitud_total_cadena].to_string(),
            &valores_array_resp[longitud_total_cadena..],
        ))
    }

    fn aislar_null(valores_array_resp: &str) -> Result<(String, &str), ExcepcionRESP> {
        if let Some(resto) = valores_array_resp.strip_prefix(NULL_RESP) {
            Ok((NULL_RESP.to_string(), resto))
        } else {
            Err(ExcepcionRESP::NullFormato)
        }
    }

    fn aislar_array(valores_array_resp: &str) -> Result<(String, &str), ExcepcionRESP> {
        let (prefijo_longitud_array, resto_de_la_cadena) = valores_array_resp
            .split_once(CRLF)
            .ok_or(ExcepcionRESP::ArrayFormato)?;

        let cantidad_elementos_array = prefijo_longitud_array[1..]
            .parse::<usize>()
            .map_err(|_| ExcepcionRESP::ParsearEntero)?;

        let mut total_longitud_cadena_array: usize = prefijo_longitud_array.len() + 2;
        let mut cadena_restante_a_aislar: &str = resto_de_la_cadena;

        for _ in 0..cantidad_elementos_array {
            let (siguiente_valor, valores_restantes) =
                Self::aislar_siguiente_valor(cadena_restante_a_aislar)?;
            total_longitud_cadena_array += siguiente_valor.len();
            cadena_restante_a_aislar = valores_restantes;
        }

        // Verificar que la longitud calculada no exceda el tamaño del string
        if total_longitud_cadena_array > valores_array_resp.len() {
            return Err(ExcepcionRESP::ArrayFormato);
        }

        Ok((
            valores_array_resp[..total_longitud_cadena_array].to_string(),
            &valores_array_resp[total_longitud_cadena_array..],
        ))
    }

    fn crear_null() -> String {
        NULL_RESP.to_string()
    }

    fn parsear_null(valor: &str) -> Result<ValorRESP, ExcepcionRESP> {
        if valor == NULL_RESP {
            Ok(ValorRESP::Null)
        } else {
            Err(ExcepcionRESP::NullFormato)
        }
    }

    fn quitar_prefijo_y_final(valor: &str) -> String {
        valor[1..].trim_end_matches(CRLF).to_string()
    }

    fn quitar_crlf(valor: &str) -> String {
        valor.chars().filter(|&c| c != '\r' && c != '\n').collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crea_un_simple_string() {
        let string_mock: ValorRESP = ValorRESP::SimpleString("OK".to_owned());

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&string_mock);

        assert_eq!(resultado_resp, "+OK\r\n");
    }

    #[test]
    fn crea_un_simple_string_sin_crlf() {
        let string_mock: ValorRESP = ValorRESP::SimpleString("O\r\nK".to_owned());

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&string_mock);

        assert_eq!(resultado_resp, "+OK\r\n");
    }

    #[test]
    fn crea_un_simple_error() {
        let prefijo_error_mock: String = "ERR".to_owned();
        let mensaje_error_mock: String = "message".to_owned();

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&ValorRESP::SimpleError(
            prefijo_error_mock,
            mensaje_error_mock,
        ));

        assert_eq!(resultado_resp, "-ERR message\r\n");
    }

    #[test]
    fn crea_un_simple_error_sin_crlf() {
        let prefijo_error_mock: String = "E\r\nRR".to_owned();
        let mensaje_error_mock: String = "mes\r\nsage".to_owned();

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&ValorRESP::SimpleError(
            prefijo_error_mock,
            mensaje_error_mock,
        ));

        assert_eq!(resultado_resp, "-ERR message\r\n");
    }

    #[test]
    fn crea_un_integer() {
        let numero_mock: ValorRESP = ValorRESP::Integer(1000);

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&numero_mock);

        assert_eq!(resultado_resp, ":1000\r\n");
    }

    #[test]
    fn crea_un_bulk_string() {
        let bulk_string_mock: ValorRESP = ValorRESP::BulkString("hello".to_owned());

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&bulk_string_mock);

        assert_eq!(resultado_resp, "$5\r\nhello\r\n");
    }

    #[test]
    fn crea_un_array() {
        let primer_valor_bulk_string: ValorRESP = ValorRESP::BulkString("hello".to_owned());
        let segundo_valor_bulk_string: ValorRESP = ValorRESP::BulkString("world".to_owned());

        let valores_resp_mock: ValorRESP =
            ValorRESP::Array(vec![primer_valor_bulk_string, segundo_valor_bulk_string]);

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&valores_resp_mock);

        assert_eq!(resultado_resp, "*2\r\n$5\r\nhello\r\n$5\r\nworld\r\n");
    }

    #[test]
    fn crea_un_array_vacio() {
        let valores_resp_mock: ValorRESP = ValorRESP::Array(vec![]);

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&valores_resp_mock);

        assert_eq!(resultado_resp, "*0\r\n");
    }

    #[test]
    fn crea_un_array_anidado() {
        let primer_valor_entero: ValorRESP = ValorRESP::Integer(1);
        let segundo_valor_entero: ValorRESP = ValorRESP::Integer(2);
        let tercer_valor_entero: ValorRESP = ValorRESP::Integer(3);

        let primer_valor_simple_string: ValorRESP = ValorRESP::SimpleString("OK".to_owned());
        let segundo_valor_simple_error: ValorRESP =
            ValorRESP::SimpleError("ERR".to_owned(), "message".to_owned());

        let tercer_array_resp_mock: ValorRESP =
            ValorRESP::Array(vec![primer_valor_simple_string, segundo_valor_simple_error]);
        let segundo_array_resp_mock: ValorRESP = ValorRESP::Array(vec![
            primer_valor_entero,
            segundo_valor_entero,
            tercer_valor_entero,
        ]);
        let primer_array_resp_mock: ValorRESP =
            ValorRESP::Array(vec![segundo_array_resp_mock, tercer_array_resp_mock]);

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&primer_array_resp_mock);

        assert_eq!(
            resultado_resp,
            "*2\r\n*3\r\n:1\r\n:2\r\n:3\r\n*2\r\n+OK\r\n-ERR message\r\n"
        );
    }

    #[test]
    fn crea_un_null() {
        let null_resp_mock: ValorRESP = ValorRESP::Null;

        let resultado_resp: String = ConstructorRESP::valor_resp_a_string(&null_resp_mock);

        assert_eq!(resultado_resp, "_\r\n");
    }

    #[test]
    fn parsea_un_simple_string() {
        let string_resp_mock: String = "+OK\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&string_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ValorRESP::SimpleString("OK".to_owned())
        );
    }

    #[test]
    fn parsea_un_simple_error() {
        let simple_error_resp_mock: String = "-ERR message\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&simple_error_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ValorRESP::SimpleError("ERR".to_owned(), "message".to_owned())
        );
    }

    #[test]
    fn retorna_error_parsea_un_simple_error() {
        let simple_error_resp_mock: String = "-ERRmessage\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&simple_error_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::SimpleErrorFormato
        );
    }

    #[test]
    fn parsea_un_integer() {
        let integer_resp_mock: String = ":1000\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&integer_resp_mock).unwrap();

        assert_eq!(resultado_valor_resp, ValorRESP::Integer(1000));
    }

    #[test]
    fn retorna_error_parsea_un_integer() {
        let integer_resp_mock: String = ":mil\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&integer_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::ParsearEntero
        );
    }

    #[test]
    fn parsea_un_bulk_string() {
        let bulk_string_resp_mock: String = "$5\r\nhello\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&bulk_string_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ValorRESP::BulkString("hello".to_owned())
        );
    }

    #[test]
    fn retorna_error_parsear_entero_parsea_un_bulk_string() {
        let integer_resp_mock: String = "$cinco\r\nhello\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&integer_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::ParsearEntero
        );
    }

    #[test]
    fn retorna_error_bulk_string_formato_parsea_un_bulk_string() {
        let integer_resp_mock: String = "$5\r\nhellooo\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&integer_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::BulkStringFormato
        );
    }

    #[test]
    fn retorna_error_bulk_string_formato_parsea_un_bulk_string_longitud_erronea() {
        let integer_resp_mock: String = "$5".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&integer_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::BulkStringFormato
        );
    }

    #[test]
    fn parsea_un_array() {
        let array_resp_mock: String = "*2\r\n$5\r\nhello\r\n$5\r\nworld\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ValorRESP::Array(vec![
                ValorRESP::BulkString("hello".to_owned()),
                ValorRESP::BulkString("world".to_owned())
            ])
        );
    }

    #[test]
    fn parsea_un_array_vacio() {
        let array_resp_mock: String = "*0\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock).unwrap();

        assert_eq!(resultado_valor_resp, ValorRESP::Array(vec![]));
    }

    #[test]
    fn parsea_un_array_con_null() {
        let array_resp_mock: String = "*2\r\n$6\r\nprueba\r\n_\r\n".to_owned();
        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ValorRESP::Array(vec![
                ValorRESP::BulkString("prueba".to_string()),
                ValorRESP::Null
            ])
        );
    }

    #[test]
    fn parsea_un_array_anidado() {
        let array_resp_mock: String =
            "*2\r\n*3\r\n:1\r\n:2\r\n:3\r\n*2\r\n+OK\r\n-ERR message\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ValorRESP::Array(vec![
                ValorRESP::Array(vec![
                    ValorRESP::Integer(1),
                    ValorRESP::Integer(2),
                    ValorRESP::Integer(3),
                ]),
                ValorRESP::Array(vec![
                    ValorRESP::SimpleString("OK".to_owned()),
                    ValorRESP::SimpleError("ERR".to_owned(), "message".to_owned())
                ])
            ])
        );
    }

    #[test]
    fn retorna_error_array_formato_parsea_un_array_sin_crlf() {
        let array_resp_mock: String = "*2".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::ArrayFormato
        );
    }

    #[test]
    fn retorna_error_parsear_entero_parsea_un_array() {
        let array_resp_mock: String = "*dos\r\n$5\r\nhello\r\n$5\r\nworld\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::ParsearEntero
        );
    }

    #[test]
    fn parsea_un_null() {
        let null_resp_mock: String = "_\r\n".to_owned();

        let resultado_valor_resp: ValorRESP =
            ConstructorRESP::string_a_valor_resp(&null_resp_mock).unwrap();

        assert_eq!(resultado_valor_resp, ValorRESP::Null);
    }

    #[test]
    fn retorna_error_parsea_un_null() {
        let null_resp_mock: String = "_\r\n\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&null_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::NullFormato
        );
    }

    #[test]
    fn retorna_error_cadena_vacia_string_a_valor_resp() {
        let array_resp_mock: String = "".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::CadenaVacia
        );
    }

    #[test]
    fn retorna_error_tipo_dato_resp_invalido_string_a_valor_resp() {
        let array_resp_mock: String = "&1000\r\n".to_owned();

        let resultado_valor_resp: Result<ValorRESP, ExcepcionRESP> =
            ConstructorRESP::string_a_valor_resp(&array_resp_mock);

        assert!(resultado_valor_resp.is_err());
        assert_eq!(
            resultado_valor_resp.unwrap_err(),
            ExcepcionRESP::TipoDeDatoRESPInvalido
        );
    }

    #[test]
    fn aisla_siguiente_valor_del_array() {
        let contenido_array_resp_mock: String = "$5\r\nhello\r\n$5\r\nworld\r\n".to_owned();

        let resultado_valor_resp: (String, &str) =
            ConstructorRESP::aislar_siguiente_valor(&contenido_array_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            ("$5\r\nhello\r\n".to_string(), "$5\r\nworld\r\n")
        );
    }

    #[test]
    fn aisla_siguiente_valor_del_array_anidado() {
        let contenido_array_resp_mock: String =
            "*3\r\n:1\r\n:2\r\n:3\r\n*2\r\n+OK\r\n-ERR message\r\n".to_owned();

        let resultado_valor_resp: (String, &str) =
            ConstructorRESP::aislar_siguiente_valor(&contenido_array_resp_mock).unwrap();

        assert_eq!(
            resultado_valor_resp,
            (
                "*3\r\n:1\r\n:2\r\n:3\r\n".to_string(),
                "*2\r\n+OK\r\n-ERR message\r\n"
            )
        );
    }

    #[test]
    fn retorna_simple_string_completo() {
        let entrada = "+OK\r\n";
        let (valor_leido, bytes_leidos) = ConstructorRESP::parsear_fragmentado(entrada).unwrap();
        assert_eq!(valor_leido, ValorRESP::SimpleString("OK".to_string()));
        assert_eq!(bytes_leidos, entrada.len());
    }

    #[test]
    fn retorna_dos_mensajes_concatenados() {
        let entrada = "+OK\r\n+OK2\r\n";
        let (valor_leido, bytes_leidos) = ConstructorRESP::parsear_fragmentado(entrada).unwrap();
        assert_eq!(valor_leido, ValorRESP::SimpleString("OK".to_string()));
        assert_eq!(bytes_leidos, 5);

        let resto = &entrada[bytes_leidos..];
        let (valor_leido, bytes_leidos) = ConstructorRESP::parsear_fragmentado(resto).unwrap();
        assert_eq!(valor_leido, ValorRESP::SimpleString("OK2".to_string()));
        assert_eq!(bytes_leidos, 6);
    }

    #[test]
    fn retorna_error_al_parsear_mensaje_incompleto() {
        let entrada = "+OK";
        let resultado = ConstructorRESP::parsear_fragmentado(entrada);
        assert!(resultado.is_err());
    }

    #[test]
    fn retorna_mensaje_recibido_por_partes() {
        let parte1 = "+O";
        let parte2 = "K\r\n";

        let mut buffer = String::new();
        buffer.push_str(parte1);
        let resultado1 = ConstructorRESP::parsear_fragmentado(&buffer);
        assert!(resultado1.is_err());

        buffer.push_str(parte2);
        let (valor_leido, bytes_leidos) = ConstructorRESP::parsear_fragmentado(&buffer).unwrap();
        assert_eq!(valor_leido, ValorRESP::SimpleString("OK".to_string()));
        assert_eq!(bytes_leidos, parte1.len() + parte2.len());
    }

    #[test]
    fn retorna_mensaje_incompleto_al_ser_vacio() {
        let input = "";
        let resultado = ConstructorRESP::parsear_fragmentado(input);
        assert_eq!(resultado, Err(ExcepcionRESP::CadenaIncompleta));
    }
}
