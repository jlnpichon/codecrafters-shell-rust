use std::{iter::Peekable, str::Chars};

use crate::parser::token::{Number, RedirectOp, Subst, Token, WordPart};

#[derive(thiserror::Error, Debug, Clone)]
pub enum LexerError {
    #[error("unexpected EOF")]
    UnexpectedEof,
    #[error("unterminated string")]
    UnterminatedString,
    #[error("illegal character {0}")]
    IllegalCharacter(char),
    #[error("invalid number {0}")]
    InvalidNumber(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum QuoteMode {
    None,
    Single,
    Double,
}

pub struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().peekable(),
        }
    }

    pub fn scan_token(&mut self) -> Result<Token, LexerError> {
        if self.skip_whitespace()? {
            return Ok(Token::Whitespace);
        }

        match self.chars.peek() {
            Some('|') => {
                self.chars.next();
                Ok(Token::Pipe)
            }
            Some(';') => {
                self.chars.next();
                Ok(Token::Semicolon)
            }
            Some('0'..='9') => self.scan_number(),
            Some('>') => {
                self.chars.next();
                if let Some('>') = self.chars.peek() {
                    self.chars.next();
                    Ok(Token::Redirect(RedirectOp::Append))
                } else {
                    Ok(Token::Redirect(RedirectOp::Output))
                }
            }
            Some('<') => {
                self.chars.next();
                Ok(Token::Redirect(RedirectOp::Input))
            }
            Some(_) => {
                let parts = self.scan_word()?;
                Ok(Token::Word(parts))
            }
            None => Ok(Token::Eof),
        }
    }

    fn scan_number(&mut self) -> Result<Token, LexerError> {
        let mut raw = String::new();

        while let Some(&c) = self.chars.peek() {
            if !c.is_ascii_digit() {
                break;
            }
            raw.push(c);
            self.chars.next();
        }

        match self.chars.peek() {
            None | Some(' ') | Some('\t') | Some('\n') | Some('|') | Some(';') | Some('>')
            | Some('<') => {
                let value = raw
                    .parse::<i64>()
                    .map_err(|_| LexerError::InvalidNumber(raw.clone()))?;

                Ok(Token::Number(Number::Int(value)))
            }
            _ => {
                let mut parts = Vec::new();
                let mut buf = raw;

                self.scan_word_tail(&mut parts, &mut buf)?;

                if !buf.is_empty() {
                    parts.push(WordPart::Literal(buf));
                }

                Ok(Token::Word(parts))
            }
        }
    }

    fn scan_word_tail(
        &mut self,
        parts: &mut Vec<WordPart>,
        buf: &mut String,
    ) -> Result<(), LexerError> {
        while let Some(&c) = self.chars.peek() {
            match c {
                '\'' | '"' => {
                    if !buf.is_empty() {
                        parts.push(WordPart::Literal(std::mem::take(buf)));
                    }
                    let quote = self.chars.next().unwrap();
                    parts.extend(self.scan_quoted(quote)?);
                }

                '$' => {
                    self.chars.next();

                    match self.chars.peek() {
                        Some(&peek) if is_word_terminator(peek) => {
                            buf.push('$');
                            continue;
                        }
                        None => {
                            buf.push('$');
                            continue;
                        }
                        _ => {}
                    };

                    if !buf.is_empty() {
                        parts.push(WordPart::Literal(std::mem::take(buf)));
                    }
                    parts.push(WordPart::Substitution(self.scan_subst()?));
                }

                '\\' => {
                    self.chars.next();
                    let next = self.chars.next().ok_or(LexerError::UnexpectedEof)?;
                    buf.push(next);
                }

                c if is_word_terminator(c) => break,

                _ => {
                    buf.push(self.chars.next().unwrap());
                }
            }
        }

        Ok(())
    }

    fn scan_word(&mut self) -> Result<Vec<WordPart>, LexerError> {
        let mut parts = Vec::new();
        let mut buf = String::new();

        self.scan_word_tail(&mut parts, &mut buf)?;

        if !buf.is_empty() {
            parts.push(WordPart::Literal(buf));
        }

        Ok(parts)
    }

    fn scan_quoted(&mut self, delim: char) -> Result<Vec<WordPart>, LexerError> {
        let mut string = String::new();
        let mode = match delim {
            '\'' => QuoteMode::Single,
            '"' => QuoteMode::Double,
            _ => QuoteMode::None,
        };

        loop {
            let c = match self.chars.peek() {
                Some(c) => *c,
                None => return Err(LexerError::UnterminatedString),
            };

            self.chars.next(); // c

            // Stop at the closing delimiter
            if c.eq_ignore_ascii_case(&delim) {
                break;
            }

            // Handle backslash escaping the next character
            let next = match c {
                // Single quote, everything is literal
                '\\' if mode == QuoteMode::Single => c,
                // Double quote, remove backslash only for '\' and '"'
                '\\' if mode == QuoteMode::Double => match self.chars.peek() {
                    Some(&c) => {
                        match c {
                            '"' | '\\' => {}
                            _ => string.push('\\'),
                        };
                        self.chars.next(); // c
                        c
                    }
                    None => return Err(LexerError::UnterminatedString),
                },
                _ => c,
            };

            string.push(next);
        }

        Ok(vec![WordPart::Literal(string)])
    }

    fn scan_subst(&mut self) -> Result<Subst, LexerError> {
        let mut buf = String::new();

        // Special case: $$ -> Variable("$")
        if let Some(&'$') = self.chars.peek() {
            self.chars.next();
            return Ok(Subst::Variable("$".to_string()));
        }

        while let Some(&c) = self.chars.peek() {
            if c.eq_ignore_ascii_case(&'$') || is_word_terminator(c) {
                break;
            }
            self.chars.next();
            buf.push(c);
        }

        Ok(Subst::Variable(buf))
    }

    fn skip_whitespace(&mut self) -> Result<bool, LexerError> {
        let mut ws = false;
        while let Some(&c) = self.chars.peek() {
            if c.is_whitespace() {
                self.chars.next();
                ws = true;
            } else {
                break;
            }
        }
        Ok(ws)
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Result<Token, LexerError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.scan_token() {
            Ok(Token::Eof) => None,
            Ok(token) => Some(Ok(token)),
            Err(err) => Some(Err(err)),
        }
    }
}

pub fn is_word_terminator(c: char) -> bool {
    c.is_whitespace() || c == '>' || c == '<' || c == '|' || c == '&'
}
