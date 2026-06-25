#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Keywords
    Select,
    From,
    Where,
    Insert,
    Into,
    Values,
    Update,
    Set,
    Delete,
    Create,
    Drop,
    Table,
    And,
    Or,
    Not,
    Null,
    True,
    False,
    IntegerKw,
    TextKw,
    BooleanKw,
    Primary,
    Key,
    Is,

    // Identifiers and literals
    Identifier(String),
    IntegerLiteral(i64),
    StringLiteral(String),

    // Operators
    Equals,
    NotEquals,
    LessThan,
    GreaterThan,
    LessEquals,
    GreaterEquals,
    Plus,
    Minus,
    Asterisk,
    Slash,

    // Punctuation
    LeftParen,
    RightParen,
    Comma,
    Semicolon,

    // End of input
    Eof,
}
