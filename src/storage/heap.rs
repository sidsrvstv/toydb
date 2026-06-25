use std::collections::HashMap;

use crate::error::{DbError, Result};
use crate::storage::tuple::Tuple;

pub struct HeapStorage {
    tables: HashMap<String, Vec<Tuple>>,
}

impl HeapStorage {
    pub fn new() -> Self {
        HeapStorage {
            tables: HashMap::new(),
        }
    }

    pub fn create_table(&mut self, name: &str) -> Result<()> {
        self.tables.insert(name.to_string(), Vec::new());
        Ok(())
    }

    pub fn drop_table(&mut self, name: &str) -> Result<()> {
        self.tables.remove(name);
        Ok(())
    }

    pub fn insert(&mut self, table: &str, tuple: Tuple) -> Result<()> {
        let rows = self
            .tables
            .get_mut(table)
            .ok_or_else(|| DbError::Storage(format!("Table '{}' not found in storage", table)))?;
        rows.push(tuple);
        Ok(())
    }

    pub fn scan(&self, table: &str) -> Result<Vec<Tuple>> {
        let rows = self
            .tables
            .get(table)
            .ok_or_else(|| DbError::Storage(format!("Table '{}' not found in storage", table)))?;
        Ok(rows.clone())
    }

    pub fn delete<F>(&mut self, table: &str, predicate: F) -> Result<u64>
    where
        F: Fn(&Tuple) -> bool,
    {
        let rows = self
            .tables
            .get_mut(table)
            .ok_or_else(|| DbError::Storage(format!("Table '{}' not found in storage", table)))?;
        let before = rows.len();
        rows.retain(|row| !predicate(row));
        Ok((before - rows.len()) as u64)
    }

    pub fn update<F, U>(&mut self, table: &str, predicate: F, transform: U) -> Result<u64>
    where
        F: Fn(&Tuple) -> bool,
        U: Fn(&mut Tuple),
    {
        let rows = self
            .tables
            .get_mut(table)
            .ok_or_else(|| DbError::Storage(format!("Table '{}' not found in storage", table)))?;
        let mut count = 0u64;
        for row in rows.iter_mut() {
            if predicate(row) {
                transform(row);
                count += 1;
            }
        }
        Ok(count)
    }
}
