pub mod codec;
pub mod connection;
pub mod messages;

use crate::catalog::Catalog;
use crate::storage::heap::HeapStorage;

pub struct Database {
    pub catalog: Catalog,
    pub storage: HeapStorage,
}

impl Database {
    pub fn new() -> Self {
        Database {
            catalog: Catalog::new(),
            storage: HeapStorage::new(),
        }
    }
}
