use crate::error::{DbError, Result};
use crate::parser::token::Token;

pub struct Lexer {
    input: Vec<char>,
    pos: usize,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Lexer {
            input: input.chars().collect(),
            pos: 0,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>> {
        let mut tokens = Vec::new();
        loop {
            let token = self.next_token()?;
            if token == Token::Eof {
                tokens.push(token);
                break;
            }
            tokens.push(token);
        }
        Ok(tokens)
    }

    fn next_token(&mut self) -> Result<Token> {
        self.skip_whitespace();

        if self.pos >= self.input.len() {
            return Ok(Token::Eof);
        }

        let ch = self.input[self.pos];

        match ch {
            '(' => { self.pos += 1; Ok(Token::LeftParen) }
            ')' => { self.pos += 1; Ok(Token::RightParen) }
            ',' => { self.pos += 1; Ok(Token::Comma) }
            ';' => { self.pos += 1; Ok(Token::Semicolon) }
            '+' => { self.pos += 1; Ok(Token::Plus) }
            '-' => { self.pos += 1; Ok(Token::Minus) }
            '*' => { self.pos += 1; Ok(Token::Asterisk) }
            '/' => { self.pos += 1; Ok(Token::Slash) }
            '=' => { self.pos += 1; Ok(Token::Equals) }
            '<' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::LessEquals)
                } else if self.peek() == Some('>') {
                    self.pos += 1;
                    Ok(Token::NotEquals)
                } else {
                    Ok(Token::LessThan)
                }
            }
            '>' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::GreaterEquals)
                } else {
                    Ok(Token::GreaterThan)
                }
            }
            '!' => {
                self.pos += 1;
                if self.peek() == Some('=') {
                    self.pos += 1;
                    Ok(Token::NotEquals)
                } else {
                    Err(DbError::Parse(format!("Unexpected character: '!'")))
                }
            }
            '\'' => self.read_string(),
            c if c.is_ascii_digit() => self.read_number(),
            c if c.is_ascii_alphabetic() || c == '_' => self.read_identifier_or_keyword(),
            _ => Err(DbError::Parse(format!("Unexpected character: '{}'", ch))),
        }
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while self.pos < self.input.len() && self.input[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn read_string(&mut self) -> Result<Token> {
        self.pos += 1; // skip opening quote
        let mut s = String::new();
        while self.pos < self.input.len() {
            let ch = self.input[self.pos];
            if ch == '\'' {
                if self.pos + 1 < self.input.len() && self.input[self.pos + 1] == '\'' {
                    s.push('\'');
                    self.pos += 2;
                } else {
                    self.pos += 1;
                    return Ok(Token::StringLiteral(s));
                }
            } else {
                s.push(ch);
                self.pos += 1;
            }
        }
        Err(DbError::Parse("Unterminated string literal".to_string()))
    }

    fn read_number(&mut self) -> Result<Token> {
        let start = self.pos;
        while self.pos < self.input.len() && self.input[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        let num_str: String = self.input[start..self.pos].iter().collect();
        let value = num_str
            .parse::<i64>()
            .map_err(|e| DbError::Parse(format!("Invalid number: {}", e)))?;
        Ok(Token::IntegerLiteral(value))
    }

    fn read_identifier_or_keyword(&mut self) -> Result<Token> {
        let start = self.pos;
        while self.pos < self.input.len()
            && (self.input[self.pos].is_ascii_alphanumeric() || self.input[self.pos] == '_')
        {
            self.pos += 1;
        }
        let word: String = self.input[start..self.pos].iter().collect();
        let token = match word.to_uppercase().as_str() {
            "SELECT" => Token::Select,
            "FROM" => Token::From,
            "WHERE" => Token::Where,
            "INSERT" => Token::Insert,
            "INTO" => Token::Into,
            "VALUES" => Token::Values,
            "UPDATE" => Token::Update,
            "SET" => Token::Set,
            "DELETE" => Token::Delete,
            "CREATE" => Token::Create,
            "DROP" => Token::Drop,
            "TABLE" => Token::Table,
            "AND" => Token::And,
            "OR" => Token::Or,
            "NOT" => Token::Not,
            "NULL" => Token::Null,
            "TRUE" => Token::True,
            "FALSE" => Token::False,
            "INTEGER" | "INT" => Token::IntegerKw,
            "TEXT" | "VARCHAR" => Token::TextKw,
            "BOOLEAN" | "BOOL" => Token::BooleanKw,
            "PRIMARY" => Token::Primary,
            "KEY" => Token::Key,
            "IS" => Token::Is,
            _ => Token::Identifier(word),
        };
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_select() {
        let mut lexer = Lexer::new("SELECT * FROM users WHERE id = 1;");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::Select,
                Token::Asterisk,
                Token::From,
                Token::Identifier("users".to_string()),
                Token::Where,
                Token::Identifier("id".to_string()),
                Token::Equals,
                Token::IntegerLiteral(1),
                Token::Semicolon,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn test_string_literal() {
        let mut lexer = Lexer::new("'hello world'");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens,
            vec![Token::StringLiteral("hello world".to_string()), Token::Eof]
        );
    }

    #[test]
    fn test_operators() {
        let mut lexer = Lexer::new("<= >= <> !=");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::LessEquals,
                Token::GreaterEquals,
                Token::NotEquals,
                Token::NotEquals,
                Token::Eof,
            ]
        );
    }
}
