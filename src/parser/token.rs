#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(Vec<WordPart>),
    Number(Number),
    Pipe,
    Redirect(RedirectOp),
    Semicolon,
    Newline,
    Whitespace,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Int(i64),
    Float(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum WordPart {
    Literal(String),
    Substitution(Subst),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Subst {
    Variable(String),       // $VAR
    VariableBraced(String), // ${VAR}
    Command(Vec<Token>),    //  $(ls -al)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RedirectOp {
    Output,
    Input,
    Append,
}

impl std::fmt::Display for Token {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::Word(_part) => todo!(),
            Token::Number(number) => write!(fmt, "{number}"),
            Token::Pipe => todo!(),
            Token::Redirect(_op) => todo!(),
            Token::Semicolon => todo!(),
            Token::Newline => todo!(),
            Token::Whitespace => todo!(),
            Token::Eof => todo!(),
        }
    }
}

impl std::fmt::Display for Number {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Number::Int(i) => write!(fmt, "{i}"),
            Number::Float(f) => write!(fmt, "{f}"),
        }
    }
}
