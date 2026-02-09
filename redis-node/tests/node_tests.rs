/* Test para probar funcionamiento de la aplicacion */
#[cfg(test)]
mod tests {

    use std::{
        io::Cursor,
        sync::{Arc, Mutex},
    };

    use logger::Logger;
    use redis_node::nodo::Nodo;
    use shared::protocolo_resp::ValorRESP;
    use shared::{
        aes::{CRYPTO_KEY, CryptoCtx},
        cluster_map,
    };
    use std::collections::HashSet;

    #[test]
    fn test_nodo_ping_pong() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![ValorRESP::BulkString("PING".to_string()),]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::SimpleString("PONG".to_string())
        );
    }

    #[test]
    fn test_nodo_set() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("SET".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::SimpleString("OK".to_string())
        );
        let key = "key".to_string();
        assert_eq!(nodo.get_manager().obtener_string(key).unwrap(), "value");
    }

    #[test]
    fn test_cargo_set_con_espacio() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("SET".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value".to_string()),
                    ValorRESP::BulkString("with".to_string()),
                    ValorRESP::BulkString("space".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::SimpleString("OK".to_string())
        );

        let key = "key".to_string();
        assert_eq!(
            nodo.get_manager().obtener_string(key).unwrap(),
            "value with space"
        );
    }

    #[test]
    fn test_nodo_get() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SET".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("GET".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Array(vec![
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value".to_string())
            ])
        );
    }

    #[test]
    fn test_delete() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SET".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("DEL".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(1)
        );
        let key = "key".to_string();
        assert_eq!(nodo.get_manager().obtener_string(key), None);
    }

    #[test]
    fn test_exist() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SET".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("EXISTS".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(1)
        );
    }

    #[test]
    fn test_exist_no_existe() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("EXISTS".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(0)
        );
    }

    #[test]
    fn test_incremento() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SET".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("5".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("INCR".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(6)
        );
    }

    #[test]
    fn test_incremento_no_existe() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("INCR".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::SimpleError("ERR".to_string(), "invalid value".to_string())
        );
    }

    #[test]
    fn test_decremento() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SET".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("5".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("DECR".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(4)
        );
    }

    #[test]
    fn test_decremento_no_existe() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("DECR".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::SimpleError("ERR".to_string(), "invalid value".to_string())
        );
    }

    #[test]
    fn test_append() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SET".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("APPEND".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("123".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(9)
        );
    }

    #[test]
    fn test_lpush() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("LPUSH".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value2".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(2)
        );
    }

    #[test]
    fn test_rpush() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("RPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("RPUSH".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value2".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(2)
        );
    }

    #[test]
    fn test_lpop() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("LPOP".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::BulkString("value1".to_string())
        );
    }

    #[test]
    fn test_rpop() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("RPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("RPOP".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::BulkString("value1".to_string())
        );
    }

    #[test]
    fn test_lrange() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value2".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("LRANGE".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("0".to_string()),
                    ValorRESP::BulkString("1".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Array(vec![
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value2".to_string()),
                ValorRESP::BulkString("value1".to_string())
            ])
        );
    }

    #[test]
    fn test_lrange_con_indice_negativo() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();

        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value2".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("LRANGE".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("-1".to_string()),
                    ValorRESP::BulkString("-1".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Array(vec![
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string())
            ])
        );
    }

    #[test]
    fn test_llen() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("LPUSH".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value2".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("LLEN".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(2)
        );
    }

    #[test]
    fn test_sadd() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("SADD".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value2".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Integer(2)
        );
    }

    #[test]
    fn test_smembers() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();

        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value2".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        let result = nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SMEMBERS".to_string()),
                ValorRESP::BulkString("key".to_string()),
            ]),
            stream,
            &id_cliente,
            false,
        );

        let result_set: HashSet<String> = match result {
            ValorRESP::Array(mut arr) if arr.len() == 2 => {
                if let ValorRESP::Array(valores) = arr.remove(1) {
                    valores
                        .into_iter()
                        .filter_map(|v| {
                            if let ValorRESP::BulkString(s) = v {
                                Some(s)
                            } else {
                                None
                            }
                        })
                        .collect()
                } else {
                    HashSet::new()
                }
            }
            _ => HashSet::new(),
        };

        let expected: HashSet<String> = vec!["value1".to_string(), "value2".to_string()]
            .into_iter()
            .collect();

        assert_eq!(result_set, expected);
    }

    #[test]
    fn test_smembers_vacio() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();

        let result = nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SMEMBERS".to_string()),
                ValorRESP::BulkString("key".to_string()),
            ]),
            stream,
            &id_cliente,
            false,
        );

        assert_eq!(
            result,
            ValorRESP::Array(vec![
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::Null
            ])
        );
    }

    #[test]
    fn test_sismember() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("SISMEMBER".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value1".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Array(vec![
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
                ValorRESP::Integer(1)
            ]),
        );
    }

    #[test]
    fn test_sismember_no_existe() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );

        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("SISMEMBER".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value2".to_string()),
                ]),
                stream,
                &id_cliente,
                false
            ),
            ValorRESP::Array(vec![
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value2".to_string()),
                ValorRESP::Integer(0)
            ]),
        );
    }

    #[test]
    fn test_scard() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        assert_eq!(
            nodo.procesar_mensaje(
                ValorRESP::Array(vec![
                    ValorRESP::BulkString("SADD".to_string()),
                    ValorRESP::BulkString("key".to_string()),
                    ValorRESP::BulkString("value1".to_string()),
                ]),
                stream.clone(),
                &id_cliente,
                false,
            ),
            ValorRESP::Integer(1)
        );
    }

    #[test]
    fn test_comando_desconocido() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "master".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        let respuesta = nodo.procesar_mensaje(
            ValorRESP::Array(vec![ValorRESP::BulkString("UNKNOWN".to_string())]),
            stream,
            &id_cliente,
            false,
        );
        assert_eq!(
            respuesta,
            ValorRESP::SimpleError("ERR".to_string(), "unknown command".to_string())
        );
    }

    // Test hash slots
    #[test]
    fn test_es_duenio_de_slot() {
        let mut cluster_map = cluster_map::ClusterMap::default();
        cluster_map.set_ip("3213124".to_string());
        cluster_map.actualizar_cluster_map(
            "1".to_string(),
            "3213124".to_string(),
            0,
            16384,
            "master".to_string(),
            true,
        );
        assert!(cluster_map.es_duenio_de_slot("test_key"));
    }

    #[test]
    fn test_no_es_duenio_de_slot() {
        let mut cluster_map = cluster_map::ClusterMap::default();
        cluster_map.set_ip("3213124".to_string());
        cluster_map.actualizar_cluster_map(
            "1".to_string(),
            "3213124".to_string(),
            0,
            1,
            "master".to_string(),
            true,
        );
        assert!(!cluster_map.es_duenio_de_slot("test_key2"));
    }

    #[test]
    fn test_es_duenio_pero_sin_permisos() {
        let mut nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1:7878".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        nodo.actualizar_cluster_map(
            "1".to_string(),
            "127.0.0.1:7878".to_string(),
            0,
            16383,
            "slave".to_string(),
            true,
        );
        let stream: Arc<Mutex<Cursor<Vec<_>>>> = Arc::new(Mutex::new(Cursor::new(Vec::new())));
        let id_cliente = "cliente1".to_string();
        let respuesta = nodo.procesar_mensaje(
            ValorRESP::Array(vec![
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ]),
            stream.clone(),
            &id_cliente,
            false,
        );
        assert_eq!(
            respuesta,
            ValorRESP::Array(vec![
                ValorRESP::BulkString("MOVED".to_string()),
                ValorRESP::BulkString("127.0.0.1:7884".to_string()),
                ValorRESP::BulkString("12539".to_string()),
                ValorRESP::BulkString("SADD".to_string()),
                ValorRESP::BulkString("key".to_string()),
                ValorRESP::BulkString("value1".to_string()),
            ])
        );
    }

    //test para probar el cargado de la configuracion desde el archivo
    #[test]
    fn test_cargar_configuracion() {
        let nodo = Nodo::new(
            1.to_string(),
            "127.0.0.1".to_string(),
            Arc::new(Logger::new("nodo".to_string().into())),
            false,
            Arc::new(CryptoCtx::new(*CRYPTO_KEY)),
        );
        assert_eq!(nodo.get_id(), 1);
        assert_eq!(nodo.get_ip(), "127.0.0.1");
    }
}
