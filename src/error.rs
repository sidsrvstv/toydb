use std::fmt;
use std::io;

#[derive(Debug)]
pub enum DbError {
    Parse(String),
    Catalog(String),
    Storage(String),
    Execution(String),
    Protocol(String),
    Io(io::Error),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Parse(msg) => write!(f, "Parse error: {}", msg),
            DbError::Catalog(msg) => write!(f, "Catalog error: {}", msg),
            DbError::Storage(msg) => write!(f, "Storage error: {}", msg),
            DbError::Execution(msg) => write!(f, "Execution error: {}", msg),
            DbError::Protocol(msg) => write!(f, "Protocol error: {}", msg),
            DbError::Io(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl std::error::Error for DbError {}

impl From<io::Error> for DbError {
    fn from(e: io::Error) -> Self {
        DbError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, DbError>;
