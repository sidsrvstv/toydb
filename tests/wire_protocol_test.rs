use bytes::{BufMut, BytesMut};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

use toydb::protocol::connection::handle_connection;
use toydb::protocol::Database;

async fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let db = Arc::new(Mutex::new(Database::new()));

    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let db = db.clone();
            tokio::spawn(async move {
                handle_connection(stream, db).await;
            });
        }
    });

    port
}

fn build_startup_message() -> BytesMut {
    let mut params = BytesMut::new();
    params.extend_from_slice(b"user\0test\0database\0test\0\0");

    let len = 4 + 4 + params.len(); // length + version + params
    let mut buf = BytesMut::new();
    buf.put_i32(len as i32);
    buf.put_i32(196608); // protocol 3.0
    buf.extend_from_slice(&params);
    buf
}

fn build_query_message(sql: &str) -> BytesMut {
    let mut buf = BytesMut::new();
    buf.put_u8(b'Q');
    let len = 4 + sql.len() + 1; // length field + sql + null terminator
    buf.put_i32(len as i32);
    buf.extend_from_slice(sql.as_bytes());
    buf.put_u8(0);
    buf
}

#[tokio::test]
async fn test_startup_and_query() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    // Send startup
    let startup = build_startup_message();
    stream.write_all(&startup).await.unwrap();

    // Read response (AuthenticationOk + ParameterStatus + BackendKeyData + ReadyForQuery)
    let mut buf = vec![0u8; 4096];
    let n = stream.read(&mut buf).await.unwrap();
    assert!(n > 0);
    // First byte should be 'R' (AuthenticationOk)
    assert_eq!(buf[0], b'R');

    // Send CREATE TABLE
    let query = build_query_message("CREATE TABLE test (id INTEGER, name TEXT)");
    stream.write_all(&query).await.unwrap();

    let n = stream.read(&mut buf).await.unwrap();
    assert!(n > 0);
    // Should contain CommandComplete ('C') and ReadyForQuery ('Z')
    assert!(buf[..n].contains(&b'C'));
    assert!(buf[..n].contains(&b'Z'));

    // Send INSERT
    let query = build_query_message("INSERT INTO test VALUES (1, 'hello')");
    stream.write_all(&query).await.unwrap();

    let n = stream.read(&mut buf).await.unwrap();
    assert!(n > 0);
    assert!(buf[..n].contains(&b'C'));

    // Send SELECT
    let query = build_query_message("SELECT * FROM test");
    stream.write_all(&query).await.unwrap();

    let n = stream.read(&mut buf).await.unwrap();
    assert!(n > 0);
    // Should contain RowDescription ('T'), DataRow ('D'), CommandComplete ('C'), ReadyForQuery ('Z')
    let response = &buf[..n];
    assert!(response.contains(&b'T'));
    assert!(response.contains(&b'D'));
    assert!(response.contains(&b'C'));
    assert!(response.contains(&b'Z'));

    // Verify the data contains "hello"
    let response_str = String::from_utf8_lossy(response);
    assert!(response_str.contains("hello"));
}

#[tokio::test]
async fn test_error_handling() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    // Startup
    let startup = build_startup_message();
    stream.write_all(&startup).await.unwrap();
    let mut buf = vec![0u8; 4096];
    stream.read(&mut buf).await.unwrap();

    // Query a non-existent table
    let query = build_query_message("SELECT * FROM nonexistent");
    stream.write_all(&query).await.unwrap();

    let n = stream.read(&mut buf).await.unwrap();
    assert!(n > 0);
    // Should contain ErrorResponse ('E') and ReadyForQuery ('Z')
    let response = &buf[..n];
    assert!(response.contains(&b'E'));
    assert!(response.contains(&b'Z'));
}

#[tokio::test]
async fn test_ssl_reject() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    // Send SSL request
    let mut ssl_req = BytesMut::new();
    ssl_req.put_i32(8); // length
    ssl_req.put_i32(80877103); // SSL request code
    stream.write_all(&ssl_req).await.unwrap();

    // Should get 'N' back
    let mut buf = vec![0u8; 1];
    let n = stream.read(&mut buf).await.unwrap();
    assert_eq!(n, 1);
    assert_eq!(buf[0], b'N');
}
