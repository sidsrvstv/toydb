use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use toydb::protocol::connection::handle_connection;
use toydb::protocol::Database;

#[tokio::main]
async fn main() {
    let addr = "127.0.0.1:5433";
    println!("ToyDB starting on {}", addr);

    let listener = TcpListener::bind(addr).await.expect("Failed to bind");
    let db = Arc::new(Mutex::new(Database::new()));

    println!("Ready to accept connections");

    loop {
        match listener.accept().await {
            Ok((stream, addr)) => {
                println!("New connection from {}", addr);
                let db = db.clone();
                tokio::spawn(async move {
                    handle_connection(stream, db).await;
                    println!("Connection from {} closed", addr);
                });
            }
            Err(e) => {
                eprintln!("Failed to accept connection: {}", e);
            }
        }
    }
}
