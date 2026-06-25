pub mod eval;
pub mod seq_scan;

use crate::catalog::schema::{Column, TableSchema};
use crate::catalog::Catalog;
use crate::error::{DbError, Result};
use crate::parser::ast::*;
use crate::storage::heap::HeapStorage;
use crate::storage::tuple::Tuple;
use crate::types::Value;

use eval::eval_expr;

pub enum ExecuteResult {
    CreateTable,
    DropTable,
    Insert(u64),
    Select {
        columns: Vec<Column>,
        rows: Vec<Tuple>,
    },
    Update(u64),
    Delete(u64),
}

pub struct Executor<'a> {
    catalog: &'a mut Catalog,
    storage: &'a mut HeapStorage,
}

impl<'a> Executor<'a> {
    pub fn new(catalog: &'a mut Catalog, storage: &'a mut HeapStorage) -> Self {
        Executor { catalog, storage }
    }

    pub fn execute(&mut self, stmt: Statement) -> Result<ExecuteResult> {
        match stmt {
            Statement::CreateTable { name, columns } => self.exec_create_table(name, columns),
            Statement::DropTable { name } => self.exec_drop_table(name),
            Statement::Insert { table, columns, values } => {
                self.exec_insert(table, columns, values)
            }
            Statement::Select { columns, from, where_clause } => {
                self.exec_select(columns, from, where_clause)
            }
            Statement::Update { table, assignments, where_clause } => {
                self.exec_update(table, assignments, where_clause)
            }
            Statement::Delete { table, where_clause } => self.exec_delete(table, where_clause),
        }
    }

    fn exec_create_table(
        &mut self,
        name: String,
        col_defs: Vec<ColumnDef>,
    ) -> Result<ExecuteResult> {
        let columns: Vec<Column> = col_defs
            .into_iter()
            .map(|cd| Column {
                name: cd.name,
                data_type: cd.data_type,
                nullable: cd.nullable,
                is_primary_key: cd.is_primary_key,
            })
            .collect();

        let schema = TableSchema {
            name: name.clone(),
            columns,
        };

        self.catalog.create_table(schema)?;
        self.storage.create_table(&name)?;
        Ok(ExecuteResult::CreateTable)
    }

    fn exec_drop_table(&mut self, name: String) -> Result<ExecuteResult> {
        self.catalog.drop_table(&name)?;
        self.storage.drop_table(&name)?;
        Ok(ExecuteResult::DropTable)
    }

    fn exec_insert(
        &mut self,
        table: String,
        columns: Option<Vec<String>>,
        value_rows: Vec<Vec<Expr>>,
    ) -> Result<ExecuteResult> {
        let schema = self.catalog.get_table(&table)?.clone();
        let mut count = 0u64;

        for exprs in value_rows {
            let tuple = if let Some(ref col_names) = columns {
                self.build_tuple_with_columns(&schema, col_names, &exprs)?
            } else {
                self.build_tuple_positional(&schema, &exprs)?
            };
            self.validate_tuple(&schema, &tuple)?;
            self.storage.insert(&table, tuple)?;
            count += 1;
        }

        Ok(ExecuteResult::Insert(count))
    }

    fn build_tuple_with_columns(
        &self,
        schema: &TableSchema,
        col_names: &[String],
        exprs: &[Expr],
    ) -> Result<Tuple> {
        if col_names.len() != exprs.len() {
            return Err(DbError::Execution(
                "Column count does not match value count".to_string(),
            ));
        }

        let empty_row: Tuple = Vec::new();
        let mut tuple: Tuple = vec![Value::Null; schema.columns.len()];
        for (i, col_name) in col_names.iter().enumerate() {
            let idx = schema.column_index(col_name).ok_or_else(|| {
                DbError::Execution(format!("Column '{}' not found", col_name))
            })?;
            tuple[idx] = eval_expr(&exprs[i], &empty_row, &[])?;
        }
        Ok(tuple)
    }

    fn build_tuple_positional(
        &self,
        schema: &TableSchema,
        exprs: &[Expr],
    ) -> Result<Tuple> {
        if exprs.len() != schema.columns.len() {
            return Err(DbError::Execution(format!(
                "Expected {} values, got {}",
                schema.columns.len(),
                exprs.len()
            )));
        }
        let empty_row: Tuple = Vec::new();
        let mut tuple = Vec::with_capacity(exprs.len());
        for expr in exprs {
            tuple.push(eval_expr(expr, &empty_row, &[])?);
        }
        Ok(tuple)
    }

    fn validate_tuple(&self, schema: &TableSchema, tuple: &Tuple) -> Result<()> {
        for (i, col) in schema.columns.iter().enumerate() {
            let val = &tuple[i];
            if !col.nullable && *val == Value::Null {
                return Err(DbError::Execution(format!(
                    "Column '{}' cannot be NULL",
                    col.name
                )));
            }
            if let Some(ref val_type) = val.data_type() {
                if *val_type != col.data_type {
                    return Err(DbError::Execution(format!(
                        "Type mismatch for column '{}': expected {}, got {:?}",
                        col.name, col.data_type, val_type
                    )));
                }
            }
        }
        Ok(())
    }

    fn exec_select(
        &mut self,
        select_items: Vec<SelectItem>,
        from: String,
        where_clause: Option<Expr>,
    ) -> Result<ExecuteResult> {
        let schema = self.catalog.get_table(&from)?.clone();
        let all_rows = self.storage.scan(&from)?;

        // Filter
        let filtered: Vec<Tuple> = if let Some(ref predicate) = where_clause {
            all_rows
                .into_iter()
                .filter(|row| {
                    matches!(
                        eval_expr(predicate, row, &schema.columns),
                        Ok(Value::Boolean(true))
                    )
                })
                .collect()
        } else {
            all_rows
        };

        // Project
        let (result_columns, result_rows) = match &select_items[..] {
            [SelectItem::AllColumns] => (schema.columns.clone(), filtered),
            _ => {
                let col_indices: Vec<usize> = select_items
                    .iter()
                    .map(|item| match item {
                        SelectItem::Column(name) => schema
                            .column_index(name)
                            .ok_or_else(|| {
                                DbError::Execution(format!("Column '{}' not found", name))
                            }),
                        SelectItem::AllColumns => unreachable!(),
                    })
                    .collect::<Result<Vec<_>>>()?;

                let projected_cols: Vec<Column> =
                    col_indices.iter().map(|&i| schema.columns[i].clone()).collect();

                let projected_rows: Vec<Tuple> = filtered
                    .into_iter()
                    .map(|row| col_indices.iter().map(|&i| row[i].clone()).collect())
                    .collect();

                (projected_cols, projected_rows)
            }
        };

        Ok(ExecuteResult::Select {
            columns: result_columns,
            rows: result_rows,
        })
    }

    fn exec_update(
        &mut self,
        table: String,
        assignments: Vec<Assignment>,
        where_clause: Option<Expr>,
    ) -> Result<ExecuteResult> {
        let schema = self.catalog.get_table(&table)?.clone();

        let assignment_indices: Vec<(usize, Expr)> = assignments
            .into_iter()
            .map(|a| {
                let idx = schema.column_index(&a.column).ok_or_else(|| {
                    DbError::Execution(format!("Column '{}' not found", a.column))
                })?;
                Ok((idx, a.value))
            })
            .collect::<Result<Vec<_>>>()?;

        let schema_for_pred = schema.clone();
        let schema_for_update = schema;

        let predicate = move |row: &Tuple| -> bool {
            if let Some(ref expr) = where_clause {
                matches!(
                    eval_expr(expr, row, &schema_for_pred.columns),
                    Ok(Value::Boolean(true))
                )
            } else {
                true
            }
        };

        let transform = move |row: &mut Tuple| {
            for (idx, expr) in &assignment_indices {
                if let Ok(val) = eval_expr(expr, row, &schema_for_update.columns) {
                    row[*idx] = val;
                }
            }
        };

        let count = self.storage.update(&table, predicate, transform)?;
        Ok(ExecuteResult::Update(count))
    }

    fn exec_delete(
        &mut self,
        table: String,
        where_clause: Option<Expr>,
    ) -> Result<ExecuteResult> {
        let schema = self.catalog.get_table(&table)?.clone();

        let predicate = move |row: &Tuple| -> bool {
            if let Some(ref expr) = where_clause {
                matches!(
                    eval_expr(expr, row, &schema.columns),
                    Ok(Value::Boolean(true))
                )
            } else {
                true
            }
        };

        let count = self.storage.delete(&table, predicate)?;
        Ok(ExecuteResult::Delete(count))
    }
}
