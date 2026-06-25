use crate::error::{DbError, Result};
use crate::parser::ast::*;
use crate::parser::token::Token;
use crate::types::DataType;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    pub fn parse_statement(&mut self) -> Result<Statement> {
        let stmt = match self.peek() {
            Token::Select => self.parse_select(),
            Token::Insert => self.parse_insert(),
            Token::Update => self.parse_update(),
            Token::Delete => self.parse_delete(),
            Token::Create => self.parse_create_table(),
            Token::Drop => self.parse_drop_table(),
            _ => Err(DbError::Parse(format!(
                "Unexpected token: {:?}",
                self.peek()
            ))),
        }?;

        if self.peek() == &Token::Semicolon {
            self.advance();
        }

        Ok(stmt)
    }

    fn parse_select(&mut self) -> Result<Statement> {
        self.expect(Token::Select)?;

        let columns = self.parse_select_columns()?;

        self.expect(Token::From)?;
        let from = self.expect_identifier()?;

        let where_clause = if self.peek() == &Token::Where {
            self.advance();
            Some(self.parse_expr()?)
        } else {
            None
        };

        Ok(Statement::Select {
            columns,
            from,
            where_clause,
        })
    }

    fn parse_select_columns(&mut self) -> Result<Vec<SelectItem>> {
        let mut items = Vec::new();

        if self.peek() == &Token::Asterisk {
            self.advance();
            return Ok(vec![SelectItem::AllColumns]);
        }

        items.push(SelectItem::Column(self.expect_identifier()?));
        while self.peek() == &Token::Comma {
            self.advance();
            items.push(SelectItem::Column(self.expect_identifier()?));
        }

        Ok(items)
    }

    fn parse_insert(&mut self) -> Result<Statement> {
        self.expect(Token::Insert)?;
        self.expect(Token::Into)?;
        let table = self.expect_identifier()?;

        let columns = if self.peek() == &Token::LeftParen {
            self.advance();
            let cols = self.parse_identifier_list()?;
            self.expect(Token::RightParen)?;
            Some(cols)
        } else {
            None
        };

        self.expect(Token::Values)?;

        let mut value_rows = Vec::new();
        value_rows.push(self.parse_value_row()?);
        while self.peek() == &Token::Comma {
            self.advance();
            value_rows.push(self.parse_value_row()?);
        }

        Ok(Statement::Insert {
            table,
            columns,
            values: value_rows,
        })
    }

    fn parse_value_row(&mut self) -> Result<Vec<Expr>> {
        self.expect(Token::LeftParen)?;
        let mut exprs = Vec::new();
        exprs.push(self.parse_expr()?);
        while self.peek() == &Token::Comma {
            self.advance();
            exprs.push(self.parse_expr()?);
        }
        self.expect(Token::RightParen)?;
        Ok(exprs)
    }

    fn parse_update(&mut self) -> Result<Statement> {
        self.expect(Token::Update)?;
        let table = self.expect_identifier()?;
        self.expect(Token::Set)?;

        let mut assignments = Vec::new();
        assignments.push(self.parse_assignment()?);
        while self.peek() == &Token::Comma {
            self.advance();
            assignments.push(self.parse_assignment()?);
        }

        let where_clause = if self.peek() == &Token::Where {
            self.advance();
            Some(self.parse_expr()?)
        } else {
            None
        };

        Ok(Statement::Update {
            table,
            assignments,
            where_clause,
        })
    }

    fn parse_assignment(&mut self) -> Result<Assignment> {
        let column = self.expect_identifier()?;
        self.expect(Token::Equals)?;
        let value = self.parse_expr()?;
        Ok(Assignment { column, value })
    }

    fn parse_delete(&mut self) -> Result<Statement> {
        self.expect(Token::Delete)?;
        self.expect(Token::From)?;
        let table = self.expect_identifier()?;

        let where_clause = if self.peek() == &Token::Where {
            self.advance();
            Some(self.parse_expr()?)
        } else {
            None
        };

        Ok(Statement::Delete {
            table,
            where_clause,
        })
    }

    fn parse_create_table(&mut self) -> Result<Statement> {
        self.expect(Token::Create)?;
        self.expect(Token::Table)?;
        let name = self.expect_identifier()?;

        self.expect(Token::LeftParen)?;
        let mut columns = Vec::new();
        columns.push(self.parse_column_def()?);
        while self.peek() == &Token::Comma {
            self.advance();
            columns.push(self.parse_column_def()?);
        }
        self.expect(Token::RightParen)?;

        Ok(Statement::CreateTable { name, columns })
    }

    fn parse_column_def(&mut self) -> Result<ColumnDef> {
        let name = self.expect_identifier()?;
        let data_type = self.parse_data_type()?;

        let mut nullable = true;
        let mut is_primary_key = false;

        loop {
            match self.peek() {
                Token::Not => {
                    self.advance();
                    self.expect(Token::Null)?;
                    nullable = false;
                }
                Token::Primary => {
                    self.advance();
                    self.expect(Token::Key)?;
                    is_primary_key = true;
                    nullable = false;
                }
                _ => break,
            }
        }

        Ok(ColumnDef {
            name,
            data_type,
            nullable,
            is_primary_key,
        })
    }

    fn parse_data_type(&mut self) -> Result<DataType> {
        match self.peek().clone() {
            Token::IntegerKw => {
                self.advance();
                Ok(DataType::Integer)
            }
            Token::TextKw => {
                self.advance();
                Ok(DataType::Text)
            }
            Token::BooleanKw => {
                self.advance();
                Ok(DataType::Boolean)
            }
            other => Err(DbError::Parse(format!(
                "Expected data type, got {:?}",
                other
            ))),
        }
    }

    fn parse_drop_table(&mut self) -> Result<Statement> {
        self.expect(Token::Drop)?;
        self.expect(Token::Table)?;
        let name = self.expect_identifier()?;
        Ok(Statement::DropTable { name })
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_or_expr()
    }

    fn parse_or_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_and_expr()?;
        while self.peek() == &Token::Or {
            self.advance();
            let right = self.parse_and_expr()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op: BinOp::Or,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and_expr(&mut self) -> Result<Expr> {
        let mut left = self.parse_not_expr()?;
        while self.peek() == &Token::And {
            self.advance();
            let right = self.parse_not_expr()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op: BinOp::And,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_not_expr(&mut self) -> Result<Expr> {
        if self.peek() == &Token::Not {
            self.advance();
            let expr = self.parse_comparison()?;
            Ok(Expr::Not(Box::new(expr)))
        } else {
            self.parse_comparison()
        }
    }

    fn parse_comparison(&mut self) -> Result<Expr> {
        let left = self.parse_addition()?;

        // Handle IS NULL / IS NOT NULL
        if self.peek() == &Token::Is {
            self.advance();
            if self.peek() == &Token::Not {
                self.advance();
                self.expect(Token::Null)?;
                return Ok(Expr::IsNotNull(Box::new(left)));
            } else {
                self.expect(Token::Null)?;
                return Ok(Expr::IsNull(Box::new(left)));
            }
        }

        let op = match self.peek() {
            Token::Equals => BinOp::Eq,
            Token::NotEquals => BinOp::NotEq,
            Token::LessThan => BinOp::Lt,
            Token::GreaterThan => BinOp::Gt,
            Token::LessEquals => BinOp::LtEq,
            Token::GreaterEquals => BinOp::GtEq,
            _ => return Ok(left),
        };
        self.advance();
        let right = self.parse_addition()?;
        Ok(Expr::BinaryOp {
            left: Box::new(left),
            op,
            right: Box::new(right),
        })
    }

    fn parse_addition(&mut self) -> Result<Expr> {
        let mut left = self.parse_multiplication()?;
        loop {
            let op = match self.peek() {
                Token::Plus => BinOp::Plus,
                Token::Minus => BinOp::Minus,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplication()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_multiplication(&mut self) -> Result<Expr> {
        let mut left = self.parse_primary()?;
        loop {
            let op = match self.peek() {
                Token::Asterisk => BinOp::Multiply,
                Token::Slash => BinOp::Divide,
                _ => break,
            };
            self.advance();
            let right = self.parse_primary()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        match self.peek().clone() {
            Token::IntegerLiteral(n) => {
                self.advance();
                Ok(Expr::Literal(LiteralValue::Integer(n)))
            }
            Token::StringLiteral(s) => {
                self.advance();
                Ok(Expr::Literal(LiteralValue::Text(s)))
            }
            Token::True => {
                self.advance();
                Ok(Expr::Literal(LiteralValue::Boolean(true)))
            }
            Token::False => {
                self.advance();
                Ok(Expr::Literal(LiteralValue::Boolean(false)))
            }
            Token::Null => {
                self.advance();
                Ok(Expr::Literal(LiteralValue::Null))
            }
            Token::Identifier(name) => {
                self.advance();
                Ok(Expr::ColumnRef(name))
            }
            Token::LeftParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(Token::RightParen)?;
                Ok(expr)
            }
            other => Err(DbError::Parse(format!(
                "Expected expression, got {:?}",
                other
            ))),
        }
    }

    // Helper methods

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> &Token {
        let token = self.tokens.get(self.pos).unwrap_or(&Token::Eof);
        self.pos += 1;
        token
    }

    fn expect(&mut self, expected: Token) -> Result<()> {
        let actual = self.peek().clone();
        if actual == expected {
            self.advance();
            Ok(())
        } else {
            Err(DbError::Parse(format!(
                "Expected {:?}, got {:?}",
                expected, actual
            )))
        }
    }

    fn expect_identifier(&mut self) -> Result<String> {
        match self.peek().clone() {
            Token::Identifier(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(DbError::Parse(format!(
                "Expected identifier, got {:?}",
                other
            ))),
        }
    }

    fn parse_identifier_list(&mut self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        names.push(self.expect_identifier()?);
        while self.peek() == &Token::Comma {
            self.advance();
            names.push(self.expect_identifier()?);
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::lexer::Lexer;

    fn parse(sql: &str) -> Statement {
        let mut lexer = Lexer::new(sql);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_statement().unwrap()
    }

    #[test]
    fn test_create_table() {
        let stmt = parse("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, active BOOLEAN)");
        match stmt {
            Statement::CreateTable { name, columns } => {
                assert_eq!(name, "users");
                assert_eq!(columns.len(), 3);
                assert_eq!(columns[0].name, "id");
                assert_eq!(columns[0].data_type, DataType::Integer);
                assert!(columns[0].is_primary_key);
                assert!(!columns[0].nullable);
                assert_eq!(columns[1].name, "name");
                assert!(!columns[1].nullable);
                assert_eq!(columns[2].name, "active");
                assert!(columns[2].nullable);
            }
            _ => panic!("Expected CreateTable"),
        }
    }

    #[test]
    fn test_insert() {
        let stmt = parse("INSERT INTO users (id, name) VALUES (1, 'alice')");
        match stmt {
            Statement::Insert { table, columns, values } => {
                assert_eq!(table, "users");
                assert_eq!(columns, Some(vec!["id".to_string(), "name".to_string()]));
                assert_eq!(values.len(), 1);
                assert_eq!(values[0].len(), 2);
            }
            _ => panic!("Expected Insert"),
        }
    }

    #[test]
    fn test_select_where() {
        let stmt = parse("SELECT id, name FROM users WHERE id = 1 AND active = true");
        match stmt {
            Statement::Select { columns, from, where_clause } => {
                assert_eq!(columns.len(), 2);
                assert_eq!(from, "users");
                assert!(where_clause.is_some());
            }
            _ => panic!("Expected Select"),
        }
    }

    #[test]
    fn test_update() {
        let stmt = parse("UPDATE users SET name = 'bob' WHERE id = 1");
        match stmt {
            Statement::Update { table, assignments, where_clause } => {
                assert_eq!(table, "users");
                assert_eq!(assignments.len(), 1);
                assert_eq!(assignments[0].column, "name");
                assert!(where_clause.is_some());
            }
            _ => panic!("Expected Update"),
        }
    }

    #[test]
    fn test_delete() {
        let stmt = parse("DELETE FROM users WHERE id = 1");
        match stmt {
            Statement::Delete { table, where_clause } => {
                assert_eq!(table, "users");
                assert!(where_clause.is_some());
            }
            _ => panic!("Expected Delete"),
        }
    }
}
