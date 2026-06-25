use crate::catalog::schema::Column;
use crate::error::Result;
use crate::storage::tuple::Tuple;

pub struct SeqScan {
    rows: Vec<Tuple>,
    pos: usize,
    columns: Vec<Column>,
}

impl SeqScan {
    pub fn new(rows: Vec<Tuple>, columns: Vec<Column>) -> Self {
        SeqScan {
            rows,
            pos: 0,
            columns,
        }
    }

    pub fn next(&mut self) -> Result<Option<&Tuple>> {
        if self.pos < self.rows.len() {
            let row = &self.rows[self.pos];
            self.pos += 1;
            Ok(Some(row))
        } else {
            Ok(None)
        }
    }

    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn reset(&mut self) {
        self.pos = 0;
    }
}
