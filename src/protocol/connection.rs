use bytes::BytesMut;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Mutex;

use crate::executor::{ExecuteResult, Executor};
use crate::protocol::codec;
use crate::protocol::messages::*;
use crate::types::Value;

use super::Database;

pub async fn handle_connection(mut stream: TcpStream, db: Arc<Mutex<Database>>) {
    let mut buf = BytesMut::with_capacity(4096);

    // Phase 1: Startup
    if !handle_startup(&mut stream, &mut buf).await {
        return;
    }

    // Phase 2: Query loop
    loop {
        match read_data(&mut stream, &mut buf).await {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }

        while let Some(msg) = decode_query_message(&mut buf) {
            match msg {
                FrontendMessage::Query(sql) => {
                    handle_query(&mut stream, &db, &sql).await;
                }
                FrontendMessage::Terminate => return,
                _ => {}
            }
        }
    }
}

async fn handle_startup(stream: &mut TcpStream, buf: &mut BytesMut) -> bool {
    loop {
        match read_data(stream, buf).await {
            Ok(0) => return false,
            Ok(_) => {}
            Err(_) => return false,
        }

        match codec::decode_startup(buf) {
            Ok(Some(FrontendMessage::SslRequest)) => {
                let mut response = BytesMut::new();
                codec::encode_ssl_reject(&mut response);
                if stream.write_all(&response).await.is_err() {
                    return false;
                }
                continue;
            }
            Ok(Some(FrontendMessage::Startup { .. })) => {
                let mut response = BytesMut::new();
                codec::encode_message(&BackendMessage::AuthenticationOk, &mut response);
                codec::encode_message(
                    &BackendMessage::ParameterStatus {
                        name: "server_version".to_string(),
                        value: "0.1.0".to_string(),
                    },
                    &mut response,
                );
                codec::encode_message(
                    &BackendMessage::ParameterStatus {
                        name: "server_encoding".to_string(),
                        value: "UTF8".to_string(),
                    },
                    &mut response,
                );
                codec::encode_message(
                    &BackendMessage::ParameterStatus {
                        name: "client_encoding".to_string(),
                        value: "UTF8".to_string(),
                    },
                    &mut response,
                );
                codec::encode_message(
                    &BackendMessage::BackendKeyData {
                        process_id: std::process::id() as i32,
                        secret_key: 0,
                    },
                    &mut response,
                );
                codec::encode_message(
                    &BackendMessage::ReadyForQuery(TransactionStatus::Idle),
                    &mut response,
                );
                if stream.write_all(&response).await.is_err() {
                    return false;
                }
                return true;
            }
            Ok(None) => continue,
            _ => return false,
        }
    }
}

async fn handle_query(stream: &mut TcpStream, db: &Arc<Mutex<Database>>, sql: &str) {
    let mut response = BytesMut::new();

    let trimmed = sql.trim();
    if trimmed.is_empty() {
        codec::encode_message(&BackendMessage::EmptyQueryResponse, &mut response);
        codec::encode_message(
            &BackendMessage::ReadyForQuery(TransactionStatus::Idle),
            &mut response,
        );
        let _ = stream.write_all(&response).await;
        return;
    }

    let result = {
        let mut database = db.lock().await;
        execute_sql(&mut database, trimmed)
    };

    match result {
        Ok(exec_result) => encode_result(&exec_result, &mut response),
        Err(e) => {
            codec::encode_message(
                &BackendMessage::ErrorResponse {
                    severity: "ERROR".to_string(),
                    message: e.to_string(),
                    code: "42000".to_string(),
                },
                &mut response,
            );
        }
    }

    codec::encode_message(
        &BackendMessage::ReadyForQuery(TransactionStatus::Idle),
        &mut response,
    );
    let _ = stream.write_all(&response).await;
}

fn execute_sql(db: &mut Database, sql: &str) -> crate::error::Result<ExecuteResult> {
    let stmt = crate::parser::parse(sql)?;
    let mut executor = Executor::new(&mut db.catalog, &mut db.storage);
    executor.execute(stmt)
}

fn encode_result(result: &ExecuteResult, buf: &mut BytesMut) {
    match result {
        ExecuteResult::CreateTable => {
            codec::encode_message(
                &BackendMessage::CommandComplete("CREATE TABLE".to_string()),
                buf,
            );
        }
        ExecuteResult::DropTable => {
            codec::encode_message(
                &BackendMessage::CommandComplete("DROP TABLE".to_string()),
                buf,
            );
        }
        ExecuteResult::Insert(count) => {
            codec::encode_message(
                &BackendMessage::CommandComplete(format!("INSERT 0 {}", count)),
                buf,
            );
        }
        ExecuteResult::Select { columns, rows } => {
            let fields: Vec<FieldDescription> = columns
                .iter()
                .map(|col| FieldDescription {
                    name: col.name.clone(),
                    data_type: col.data_type.clone(),
                })
                .collect();
            codec::encode_message(&BackendMessage::RowDescription(fields), buf);

            for row in rows {
                let values: Vec<Option<String>> =
                    row.iter().map(|v| value_to_text(v)).collect();
                codec::encode_message(&BackendMessage::DataRow(values), buf);
            }

            codec::encode_message(
                &BackendMessage::CommandComplete(format!("SELECT {}", rows.len())),
                buf,
            );
        }
        ExecuteResult::Update(count) => {
            codec::encode_message(
                &BackendMessage::CommandComplete(format!("UPDATE {}", count)),
                buf,
            );
        }
        ExecuteResult::Delete(count) => {
            codec::encode_message(
                &BackendMessage::CommandComplete(format!("DELETE {}", count)),
                buf,
            );
        }
    }
}

fn value_to_text(val: &Value) -> Option<String> {
    match val {
        Value::Integer(n) => Some(n.to_string()),
        Value::Text(s) => Some(s.clone()),
        Value::Boolean(b) => Some(if *b { "t".to_string() } else { "f".to_string() }),
        Value::Null => None,
    }
}

fn decode_query_message(buf: &mut BytesMut) -> Option<FrontendMessage> {
    match codec::decode_message(buf) {
        Ok(Some(msg)) => Some(msg),
        _ => None,
    }
}

async fn read_data(stream: &mut TcpStream, buf: &mut BytesMut) -> std::io::Result<usize> {
    stream.read_buf(buf).await
}
