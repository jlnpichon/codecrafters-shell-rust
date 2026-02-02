pub mod lexer;
pub mod token;
use std::iter::Peekable;

pub use token::Subst;

pub fn parse_pipeline(input: &str) -> Result<AstPipeline, ParseError> {
    let mut parser = Parser::new(input);
    parser.parse_pipeline()
}

use crate::parser::{
    lexer::{Lexer, LexerError},
    token::{Number, RedirectOp, Token, WordPart},
};

#[derive(thiserror::Error, Clone, Debug)]
pub enum ParseError {
    #[error("lexer error")]
    Lexer(#[from] LexerError),
    #[error("expecting {expected}, got {got}")]
    UnexpectedToken { expected: String, got: String },
    #[error("unexpected eof")]
    UnexpectedEof,
    #[error("internal error: {0}")]
    InternalError(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum AstNode {
    Pipe(AstPipeline),
    And(Box<AstNode>, Box<AstNode>),
    Or(Box<AstNode>, Box<AstNode>),
    Sequence(Vec<AstNode>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AstPipeline {
    pub commands: Vec<AstCommand>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AstCommand {
    pub name: AstWord,
    pub args: Vec<AstWord>,
    pub redirect: Option<Redirect>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AstWord {
    String(String),
    Substitution(Subst),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Redirect {
    pub fd: Option<Number>,
    pub op: RedirectOp,
    pub target: Box<AstWord>,
}

pub struct Parser<'a> {
    lexer: Peekable<Lexer<'a>>,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            lexer: Lexer::new(input).peekable(),
        }
    }

    fn peek_token(&mut self) -> Option<&Result<Token, LexerError>> {
        self.lexer.peek()
    }

    fn next_token(&mut self) -> Option<Result<Token, LexerError>> {
        self.lexer.next()
    }

    pub fn consume_command(
        &mut self,
        token: Token,
        name: &mut Option<AstWord>,
        args: &mut Vec<AstWord>,
        current_parts: &mut Vec<WordPart>,
        redirect: &mut Option<Redirect>,
    ) -> Result<(), ParseError> {
        match token {
            Token::Word(parts) => current_parts.extend(parts),
            Token::Number(n) => current_parts.push(WordPart::Literal(n.to_string())),
            Token::Redirect(op) => self.parse_redirect_from_parts(op, current_parts, redirect)?,
            Token::Whitespace => self.finalize_word(current_parts, name, args),
            _ => unreachable!("filtered by caller"),
        }

        Ok(())
    }

    fn parse_command(&mut self) -> Result<Option<AstCommand>, ParseError> {
        let mut name: Option<AstWord> = None;
        let mut args: Vec<AstWord> = Vec::new();
        let mut current_parts: Vec<WordPart> = Vec::new();
        let mut redirect: Option<Redirect> = None;

        loop {
            match self.peek_token() {
                Some(Ok(Token::Word(_)))
                | Some(Ok(Token::Number(_)))
                | Some(Ok(Token::Redirect(_)))
                | Some(Ok(Token::Whitespace)) => {
                    let token = self.next_token().unwrap()?; // safe: peeked Ok
                    self.consume_command(
                        token,
                        &mut name,
                        &mut args,
                        &mut current_parts,
                        &mut redirect,
                    )?;
                }

                Some(Ok(Token::Pipe))
                | Some(Ok(Token::Semicolon))
                | Some(Ok(Token::Newline))
                | Some(Ok(Token::Eof))
                | None => break,

                Some(Err(_)) => {
                    let err = self.next_token().unwrap().unwrap_err();
                    return Err(err.into());
                }
            }
        }

        self.finish_command(&mut name, &mut args, &mut current_parts);

        Ok(name.map(|name| AstCommand {
            name,
            args,
            redirect,
        }))
    }

    fn finish_command(
        &mut self,
        name: &mut Option<AstWord>,
        args: &mut Vec<AstWord>,
        current_parts: &mut Vec<WordPart>,
    ) {
        self.finalize_word(current_parts, name, args);
    }

    fn parse_pipeline(&mut self) -> Result<AstPipeline, ParseError> {
        let mut commands = Vec::new();

        commands.push(self.parse_command()?.ok_or(ParseError::UnexpectedEof)?);

        while self.accept(Token::Pipe)? {
            self.accept_whitespace();
            if let Some(command) = self.parse_command()? {
                commands.push(command);
            }
        }

        Ok(AstPipeline { commands })
    }

    fn parse_redirect_from_parts(
        &mut self,
        op: RedirectOp,
        current_parts: &mut Vec<WordPart>,
        redirect: &mut Option<Redirect>,
    ) -> Result<(), ParseError> {
        let fd = if current_parts.len() == 1 {
            if let WordPart::Literal(s) = &current_parts[0] {
                s.parse::<i64>().ok().map(Number::Int)
            } else {
                None
            }
        } else {
            None
        };

        current_parts.clear();

        self.accept_whitespace();
        let target = Box::new(self.expect_word()?);

        *redirect = Some(Redirect { fd, op, target });
        Ok(())
    }

    fn accept_whitespace(&mut self) {
        if let Some(Ok(Token::Whitespace)) = self.peek_token() {
            self.next_token();
        }
    }

    fn accept(&mut self, expected: Token) -> Result<bool, ParseError> {
        match self.peek_token() {
            Some(Ok(token)) if *token == expected => {
                self.next_token();
                Ok(true)
            }
            Some(Ok(_)) => Ok(false),
            Some(Err(_)) => {
                let err = self.next_token().unwrap().unwrap_err();
                Err(err.into())
            }
            None => Ok(false),
        }
    }

    fn expect_word(&mut self) -> Result<AstWord, ParseError> {
        match self.next_token() {
            Some(Ok(Token::Word(parts))) => {
                let mut word = self.part_to_astword(&parts);
                if word.len() != 1 {
                    return Err(ParseError::InternalError(
                        "expect_word got multiple AstWords".into(),
                    ));
                }
                Ok(word.remove(0))
            }
            Some(Ok(token)) => Err(ParseError::UnexpectedToken {
                expected: "word".to_string(),
                got: format!("{token:?}"),
            }),
            Some(Err(err)) => Err(ParseError::Lexer(err)),
            None => Err(ParseError::UnexpectedEof),
        }
    }

    fn finalize_word(
        &mut self,
        current_parts: &mut Vec<WordPart>,
        name: &mut Option<AstWord>,
        args: &mut Vec<AstWord>,
    ) {
        if current_parts.is_empty() {
            return;
        }

        for word in self.part_to_astword(current_parts) {
            if name.is_none() {
                *name = Some(word);
            } else {
                args.push(word);
            }
        }

        current_parts.clear();
    }

    fn part_to_astword(&self, parts: &[WordPart]) -> Vec<AstWord> {
        let mut words = Vec::new();
        let mut string = String::new();

        for part in parts {
            match part {
                WordPart::Literal(l) => string.push_str(l),
                WordPart::Substitution(subst) => {
                    if !string.is_empty() {
                        words.push(AstWord::String(std::mem::take(&mut string)));
                    }
                    words.push(AstWord::Substitution(subst.clone()));
                }
            }
        }

        if !string.is_empty() {
            words.push(AstWord::String(string));
        }

        words
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_basic_command() {
        let mut parser = Parser::new("ls");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("ls".to_string()),
                args: vec![],
                redirect: None
            }
        );

        let mut parser = Parser::new("ls -al");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("ls".to_string()),
                args: vec![AstWord::String("-al".to_string())],
                redirect: None
            }
        );
    }

    #[test]
    fn test_string_concat() {
        let mut parser = Parser::new("ls '-''a'l");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("ls".to_string()),
                args: vec![AstWord::String("-al".to_string())],
                redirect: None
            }
        );

        let mut parser = Parser::new("echo 'a''b'");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("echo".to_string()),
                args: vec![AstWord::String("ab".to_string())],
                redirect: None
            }
        );

        let mut parser = Parser::new("echo 'a' 'b'");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("echo".to_string()),
                args: vec![
                    AstWord::String("a".to_string()),
                    AstWord::String("b".to_string())
                ],
                redirect: None
            }
        );
    }

    #[test]
    fn test_string_escaped() {
        let mut parser = Parser::new("echo a\\ \\ b");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("echo".to_string()),
                args: vec![AstWord::String("a  b".to_string())],
                redirect: None
            }
        );

        let mut parser = Parser::new("cat \"/tmp/fox/f\\66\"");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("/tmp/fox/f\\66".to_string())],
                redirect: None
            }
        );

        let mut parser = Parser::new("cat \"/tmp/fox/\\n39\"");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("/tmp/fox/\\n39".to_string())],
                redirect: None
            }
        );

        let mut parser = Parser::new("cat \"/tmp/fox/f\'\\'86\"");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("/tmp/fox/f'\\'86".to_string())],
                redirect: None
            }
        );

        let mut parser = Parser::new("cat /tmp/ant/'one slash \\87'");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("/tmp/ant/one slash \\87".to_string())],
                redirect: None
            }
        );
    }

    #[test]
    fn test_string_quoted_executable() {
        let mut parser = Parser::new("'the binary' arg");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("the binary".to_string()),
                args: vec![AstWord::String("arg".to_string())],
                redirect: None
            }
        );
    }

    #[test]
    fn test_redirect() {
        let mut parser = Parser::new("cat text.txt > output.txt");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("text.txt".to_string())],
                redirect: Some(Redirect {
                    fd: None,
                    op: RedirectOp::Output,
                    target: Box::new(AstWord::String("output.txt".to_string())),
                }),
            }
        );

        let mut parser = Parser::new("cat text.txt 2> output.txt");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("text.txt".to_string())],
                redirect: Some(Redirect {
                    fd: Some(Number::Int(2)),
                    op: RedirectOp::Output,
                    target: Box::new(AstWord::String("output.txt".to_string())),
                }),
            }
        );

        let mut parser = Parser::new("cat text.txt >> output.txt");
        let cmd = parser.parse_command().unwrap().unwrap();
        assert_eq!(
            cmd,
            AstCommand {
                name: AstWord::String("cat".to_string()),
                args: vec![AstWord::String("text.txt".to_string())],
                redirect: Some(Redirect {
                    fd: None,
                    op: RedirectOp::Append,
                    target: Box::new(AstWord::String("output.txt".to_string())),
                }),
            }
        );
    }

    #[test]
    fn test_pipe() {
        let mut parser = Parser::new("cat | tac");
        let cmd = parser.parse_pipeline().unwrap();
        assert_eq!(
            cmd,
            AstPipeline {
                commands: vec![
                    AstCommand {
                        name: AstWord::String("cat".to_string()),
                        args: vec![],
                        redirect: None,
                    },
                    AstCommand {
                        name: AstWord::String("tac".to_string()),
                        args: vec![],
                        redirect: None,
                    }
                ]
            }
        );

        let mut parser = Parser::new("cat | tac | act");
        let cmd = parser.parse_pipeline().unwrap();
        assert_eq!(
            cmd,
            AstPipeline {
                commands: vec![
                    AstCommand {
                        name: AstWord::String("cat".to_string()),
                        args: vec![],
                        redirect: None,
                    },
                    AstCommand {
                        name: AstWord::String("tac".to_string()),
                        args: vec![],
                        redirect: None,
                    },
                    AstCommand {
                        name: AstWord::String("act".to_string()),
                        args: vec![],
                        redirect: None,
                    }
                ]
            }
        );
    }
}
