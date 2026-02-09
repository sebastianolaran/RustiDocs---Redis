#[derive(Debug, PartialEq, Clone)]
pub enum ValorRESP {
    SimpleString(String),
    SimpleError(String, String),
    Integer(i64),
    BulkString(String),
    Array(Vec<ValorRESP>),
    Null,
}
