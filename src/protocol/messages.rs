use crate::types::DataType;

#[derive(Debug)]
pub enum FrontendMessage {
    Startup { params: Vec<(String, String)> },
    SslRequest,
    Query(String),
    Terminate,
}

#[derive(Debug)]
pub enum BackendMessage {
    AuthenticationOk,
    ParameterStatus { name: String, value: String },
    BackendKeyData { process_id: i32, secret_key: i32 },
    ReadyForQuery(TransactionStatus),
    RowDescription(Vec<FieldDescription>),
    DataRow(Vec<Option<String>>),
    CommandComplete(String),
    ErrorResponse { severity: String, message: String, code: String },
    EmptyQueryResponse,
}

#[derive(Debug, Clone, Copy)]
pub enum TransactionStatus {
    Idle,
    InTransaction,
    Failed,
}

impl TransactionStatus {
    pub fn as_byte(self) -> u8 {
        match self {
            TransactionStatus::Idle => b'I',
            TransactionStatus::InTransaction => b'T',
            TransactionStatus::Failed => b'E',
        }
    }
}

#[derive(Debug)]
pub struct FieldDescription {
    pub name: String,
    pub data_type: DataType,
}
