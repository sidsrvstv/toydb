use crate::catalog::schema::Column;
use crate::error::{DbError, Result};
use crate::parser::ast::*;
use crate::storage::tuple::Tuple;
use crate::types::Value;

pub fn eval_expr(expr: &Expr, row: &Tuple, columns: &[Column]) -> Result<Value> {
    match expr {
        Expr::Literal(lit) => Ok(literal_to_value(lit)),
        Expr::ColumnRef(name) => {
            let idx = columns
                .iter()
                .position(|c| c.name == *name)
                .ok_or_else(|| DbError::Execution(format!("Column '{}' not found", name)))?;
            Ok(row.get(idx).cloned().unwrap_or(Value::Null))
        }
        Expr::BinaryOp { left, op, right } => {
            let left_val = eval_expr(left, row, columns)?;
            let right_val = eval_expr(right, row, columns)?;
            eval_binary_op(&left_val, op, &right_val)
        }
        Expr::IsNull(inner) => {
            let val = eval_expr(inner, row, columns)?;
            Ok(Value::Boolean(val == Value::Null))
        }
        Expr::IsNotNull(inner) => {
            let val = eval_expr(inner, row, columns)?;
            Ok(Value::Boolean(val != Value::Null))
        }
        Expr::Not(inner) => {
            let val = eval_expr(inner, row, columns)?;
            match val {
                Value::Boolean(b) => Ok(Value::Boolean(!b)),
                Value::Null => Ok(Value::Null),
                _ => Err(DbError::Execution("NOT requires a boolean".to_string())),
            }
        }
    }
}

fn literal_to_value(lit: &LiteralValue) -> Value {
    match lit {
        LiteralValue::Integer(n) => Value::Integer(*n),
        LiteralValue::Text(s) => Value::Text(s.clone()),
        LiteralValue::Boolean(b) => Value::Boolean(*b),
        LiteralValue::Null => Value::Null,
    }
}

fn eval_binary_op(left: &Value, op: &BinOp, right: &Value) -> Result<Value> {
    // NULL propagation for most operations
    if *left == Value::Null || *right == Value::Null {
        match op {
            BinOp::And => return eval_and_null(left, right),
            BinOp::Or => return eval_or_null(left, right),
            _ => return Ok(Value::Null),
        }
    }

    match op {
        BinOp::Eq => Ok(Value::Boolean(left == right)),
        BinOp::NotEq => Ok(Value::Boolean(left != right)),
        BinOp::Lt => eval_comparison(left, right, |a, b| a < b, |a, b| a < b),
        BinOp::Gt => eval_comparison(left, right, |a, b| a > b, |a, b| a > b),
        BinOp::LtEq => eval_comparison(left, right, |a, b| a <= b, |a, b| a <= b),
        BinOp::GtEq => eval_comparison(left, right, |a, b| a >= b, |a, b| a >= b),
        BinOp::Plus => eval_arithmetic(left, right, |a, b| a + b),
        BinOp::Minus => eval_arithmetic(left, right, |a, b| a - b),
        BinOp::Multiply => eval_arithmetic(left, right, |a, b| a * b),
        BinOp::Divide => {
            if let (Value::Integer(a), Value::Integer(b)) = (left, right) {
                if *b == 0 {
                    return Err(DbError::Execution("Division by zero".to_string()));
                }
                Ok(Value::Integer(a / b))
            } else {
                Err(DbError::Execution("Division requires integers".to_string()))
            }
        }
        BinOp::And => match (left, right) {
            (Value::Boolean(a), Value::Boolean(b)) => Ok(Value::Boolean(*a && *b)),
            _ => Err(DbError::Execution("AND requires booleans".to_string())),
        },
        BinOp::Or => match (left, right) {
            (Value::Boolean(a), Value::Boolean(b)) => Ok(Value::Boolean(*a || *b)),
            _ => Err(DbError::Execution("OR requires booleans".to_string())),
        },
    }
}

fn eval_and_null(left: &Value, right: &Value) -> Result<Value> {
    match (left, right) {
        (Value::Boolean(false), _) | (_, Value::Boolean(false)) => Ok(Value::Boolean(false)),
        _ => Ok(Value::Null),
    }
}

fn eval_or_null(left: &Value, right: &Value) -> Result<Value> {
    match (left, right) {
        (Value::Boolean(true), _) | (_, Value::Boolean(true)) => Ok(Value::Boolean(true)),
        _ => Ok(Value::Null),
    }
}

fn eval_comparison<F, G>(left: &Value, right: &Value, int_cmp: F, str_cmp: G) -> Result<Value>
where
    F: Fn(i64, i64) -> bool,
    G: Fn(&str, &str) -> bool,
{
    match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Boolean(int_cmp(*a, *b))),
        (Value::Text(a), Value::Text(b)) => Ok(Value::Boolean(str_cmp(a, b))),
        _ => Err(DbError::Execution(
            "Cannot compare values of different types".to_string(),
        )),
    }
}

fn eval_arithmetic<F>(left: &Value, right: &Value, op: F) -> Result<Value>
where
    F: Fn(i64, i64) -> i64,
{
    match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(op(*a, *b))),
        _ => Err(DbError::Execution(
            "Arithmetic requires integers".to_string(),
        )),
    }
}
