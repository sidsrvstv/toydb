use toydb::parser;
use toydb::parser::ast::*;
use toydb::catalog::Catalog;
use toydb::catalog::schema::{Column, TableSchema};
use toydb::executor::{ExecuteResult, Executor};
use toydb::storage::heap::HeapStorage;
use toydb::types::{DataType, Value};

fn setup() -> (Catalog, HeapStorage) {
    (Catalog::new(), HeapStorage::new())
}

fn exec(catalog: &mut Catalog, storage: &mut HeapStorage, sql: &str) -> ExecuteResult {
    let stmt = parser::parse(sql).unwrap();
    let mut executor = Executor::new(catalog, storage);
    executor.execute(stmt).unwrap()
}

#[test]
fn test_create_insert_select() {
    let (mut catalog, mut storage) = setup();

    exec(
        &mut catalog,
        &mut storage,
        "CREATE TABLE users (id INTEGER, name TEXT, active BOOLEAN)",
    );

    exec(
        &mut catalog,
        &mut storage,
        "INSERT INTO users VALUES (1, 'alice', true)",
    );
    exec(
        &mut catalog,
        &mut storage,
        "INSERT INTO users VALUES (2, 'bob', false)",
    );

    let result = exec(&mut catalog, &mut storage, "SELECT * FROM users");
    match result {
        ExecuteResult::Select { columns, rows } => {
            assert_eq!(columns.len(), 3);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0][0], Value::Integer(1));
            assert_eq!(rows[0][1], Value::Text("alice".to_string()));
            assert_eq!(rows[0][2], Value::Boolean(true));
            assert_eq!(rows[1][0], Value::Integer(2));
        }
        _ => panic!("Expected Select result"),
    }
}

#[test]
fn test_select_with_where() {
    let (mut catalog, mut storage) = setup();

    exec(
        &mut catalog,
        &mut storage,
        "CREATE TABLE items (id INTEGER, price INTEGER)",
    );
    exec(&mut catalog, &mut storage, "INSERT INTO items VALUES (1, 100)");
    exec(&mut catalog, &mut storage, "INSERT INTO items VALUES (2, 200)");
    exec(&mut catalog, &mut storage, "INSERT INTO items VALUES (3, 150)");

    let result = exec(&mut catalog, &mut storage, "SELECT id FROM items WHERE price > 120");
    match result {
        ExecuteResult::Select { columns, rows } => {
            assert_eq!(columns.len(), 1);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0][0], Value::Integer(2));
            assert_eq!(rows[1][0], Value::Integer(3));
        }
        _ => panic!("Expected Select result"),
    }
}

#[test]
fn test_update() {
    let (mut catalog, mut storage) = setup();

    exec(
        &mut catalog,
        &mut storage,
        "CREATE TABLE users (id INTEGER, name TEXT)",
    );
    exec(&mut catalog, &mut storage, "INSERT INTO users VALUES (1, 'alice')");
    exec(&mut catalog, &mut storage, "INSERT INTO users VALUES (2, 'bob')");

    let result = exec(
        &mut catalog,
        &mut storage,
        "UPDATE users SET name = 'charlie' WHERE id = 1",
    );
    match result {
        ExecuteResult::Update(count) => assert_eq!(count, 1),
        _ => panic!("Expected Update result"),
    }

    let result = exec(&mut catalog, &mut storage, "SELECT name FROM users WHERE id = 1");
    match result {
        ExecuteResult::Select { rows, .. } => {
            assert_eq!(rows[0][0], Value::Text("charlie".to_string()));
        }
        _ => panic!("Expected Select result"),
    }
}

#[test]
fn test_delete() {
    let (mut catalog, mut storage) = setup();

    exec(
        &mut catalog,
        &mut storage,
        "CREATE TABLE items (id INTEGER, name TEXT)",
    );
    exec(&mut catalog, &mut storage, "INSERT INTO items VALUES (1, 'a')");
    exec(&mut catalog, &mut storage, "INSERT INTO items VALUES (2, 'b')");
    exec(&mut catalog, &mut storage, "INSERT INTO items VALUES (3, 'c')");

    let result = exec(&mut catalog, &mut storage, "DELETE FROM items WHERE id = 2");
    match result {
        ExecuteResult::Delete(count) => assert_eq!(count, 1),
        _ => panic!("Expected Delete result"),
    }

    let result = exec(&mut catalog, &mut storage, "SELECT * FROM items");
    match result {
        ExecuteResult::Select { rows, .. } => {
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0][0], Value::Integer(1));
            assert_eq!(rows[1][0], Value::Integer(3));
        }
        _ => panic!("Expected Select result"),
    }
}

#[test]
fn test_drop_table() {
    let (mut catalog, mut storage) = setup();

    exec(&mut catalog, &mut storage, "CREATE TABLE temp (id INTEGER)");
    exec(&mut catalog, &mut storage, "DROP TABLE temp");

    let stmt = parser::parse("SELECT * FROM temp").unwrap();
    let mut executor = Executor::new(&mut catalog, &mut storage);
    assert!(executor.execute(stmt).is_err());
}

#[test]
fn test_insert_with_columns() {
    let (mut catalog, mut storage) = setup();

    exec(
        &mut catalog,
        &mut storage,
        "CREATE TABLE users (id INTEGER, name TEXT, age INTEGER)",
    );
    exec(
        &mut catalog,
        &mut storage,
        "INSERT INTO users (name, id) VALUES ('alice', 1)",
    );

    let result = exec(&mut catalog, &mut storage, "SELECT * FROM users");
    match result {
        ExecuteResult::Select { rows, .. } => {
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0][0], Value::Integer(1));
            assert_eq!(rows[0][1], Value::Text("alice".to_string()));
            assert_eq!(rows[0][2], Value::Null);
        }
        _ => panic!("Expected Select result"),
    }
}
