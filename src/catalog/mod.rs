pub mod schema;

use std::collections::HashMap;

use crate::error::{DbError, Result};
use schema::{Column, TableSchema};

pub struct Catalog {
    tables: HashMap<String, TableSchema>,
}

impl Catalog {
    pub fn new() -> Self {
        Catalog {
            tables: HashMap::new(),
        }
    }

    pub fn create_table(&mut self, schema: TableSchema) -> Result<()> {
        if self.tables.contains_key(&schema.name) {
            return Err(DbError::Catalog(format!(
                "Table '{}' already exists",
                schema.name
            )));
        }
        self.tables.insert(schema.name.clone(), schema);
        Ok(())
    }

    pub fn drop_table(&mut self, name: &str) -> Result<()> {
        if self.tables.remove(name).is_none() {
            return Err(DbError::Catalog(format!(
                "Table '{}' does not exist",
                name
            )));
        }
        Ok(())
    }

    pub fn get_table(&self, name: &str) -> Result<&TableSchema> {
        self.tables
            .get(name)
            .ok_or_else(|| DbError::Catalog(format!("Table '{}' does not exist", name)))
    }

    pub fn get_columns(&self, table: &str) -> Result<&[Column]> {
        Ok(&self.get_table(table)?.columns)
    }
}
