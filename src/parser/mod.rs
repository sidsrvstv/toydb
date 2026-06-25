pub mod ast;
pub mod lexer;
pub mod parser;
pub mod token;

use crate::error::Result;
use ast::Statement;
use lexer::Lexer;
use parser::Parser;

pub fn parse(sql: &str) -> Result<Statement> {
    let mut lexer = Lexer::new(sql);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens);
    parser.parse_statement()
}
