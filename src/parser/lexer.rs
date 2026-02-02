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

#[cfg(test)]
mod test {
    use super::*;

    macro_rules! token_word_literal {
        ($s:expr) => {
            Token::Word(vec![WordPart::Literal($s.to_string())])
        };
    }

    macro_rules! token_int {
        ($n:expr) => {
            Token::Number(Number::Int($n))
        };
    }

    macro_rules! token_word_subst {
        ($s:expr) => {
            Token::Word(vec![WordPart::Substitution(Subst::Variable(
                $s.to_string(),
            ))])
        };
    }

    macro_rules! token_word {
        ($parts:expr) => {
            Token::Word($parts)
        };
    }

    #[test]
    fn test_scan_word() {
        let mut lexer = Lexer::new("ls");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("ls"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new(" word ");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("word"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_scan_multiple_words() {
        let mut lexer = Lexer::new("ls -al");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("ls"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("-al"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new(" a   word  --help");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("word"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("--help"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_scan_string() {
        let mut lexer = Lexer::new("'a  string  '");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a  string  "));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\"a double quoted string\"");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a double quoted string"),);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("'a string with a \"'");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a string with a \""));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_unterminated_string() {
        let mut lexer = Lexer::new("'a string");
        let result = lexer.scan_token();
        assert!(matches!(result, Err(LexerError::UnterminatedString)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("'a string\"");
        let result = lexer.scan_token();
        assert!(matches!(result, Err(LexerError::UnterminatedString)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\"a string");
        let result = lexer.scan_token();
        assert!(matches!(result, Err(LexerError::UnterminatedString)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\"a string'");
        let result = lexer.scan_token();
        assert!(matches!(result, Err(LexerError::UnterminatedString)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_subst() {
        let mut lexer = Lexer::new("$");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("$"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("$ ");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("$"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("$VAR");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_subst!("VAR"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("$$");
        let token = lexer.scan_token().unwrap();
        assert_eq!(
            token,
            token_word!(vec![WordPart::Substitution(Subst::Variable(
                "$".to_string()
            )),])
        );
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("before$VAR");
        let token = lexer.scan_token().unwrap();
        assert_eq!(
            token,
            token_word!(vec![
                WordPart::Literal("before".to_string()),
                WordPart::Substitution(Subst::Variable("VAR".to_string()))
            ])
        );
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("$VAR$");
        let token = lexer.scan_token().unwrap();
        assert_eq!(
            token,
            token_word!(vec![
                WordPart::Substitution(Subst::Variable("VAR".to_string())),
                WordPart::Literal("$".to_string())
            ])
        );
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("$VAR$VAR2");
        let token = lexer.scan_token().unwrap();
        assert_eq!(
            token,
            token_word!(vec![
                WordPart::Substitution(Subst::Variable("VAR".to_string())),
                WordPart::Substitution(Subst::Variable("VAR2".to_string())),
            ])
        );
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("before$VAR$VAR2");
        let token = lexer.scan_token().unwrap();
        assert_eq!(
            token,
            token_word!(vec![
                WordPart::Literal("before".to_string()),
                WordPart::Substitution(Subst::Variable("VAR".to_string())),
                WordPart::Substitution(Subst::Variable("VAR2".to_string())),
            ])
        );
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_escaped() {
        let mut lexer = Lexer::new("\\ ");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!(" "));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("a\\ ");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a "));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("a\\     ");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a "));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("a\\ \\ b");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a  b"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("a\\ \\  b");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a  "));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("b"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\\n");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("n"));

        let mut lexer = Lexer::new("abc\\\\");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("abc\\"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\\'abc\\'");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("'abc'"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\\'\\\"a b\\'\\\"");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("\'\"a"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("b\'\""));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\"a\\ b\"");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a\\ b"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_escaped_inside_single_quotes() {
        let mut lexer = Lexer::new("'a\\\\nb'");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a\\\\nb"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("/tmp/a/'one slash'");
        let token = lexer.scan_token().unwrap();
        assert_eq!(
            token,
            token_word!(vec![
                WordPart::Literal("/tmp/a/".to_string()),
                WordPart::Literal("one slash".to_string()),
            ])
        );
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_escaped_inside_double_quotes() {
        let mut lexer = Lexer::new("\"a \\\\ b\"");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a \\ b"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("\"a \\\" b c\"");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a \" b c"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_number() {
        let mut lexer = Lexer::new("12");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_int!(12));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("12a");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("12a"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_redirect() {
        let mut lexer = Lexer::new(">");
        let token = lexer.scan_token().unwrap();
        assert!(matches!(token, Token::Redirect(RedirectOp::Output)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new(">>");
        let token = lexer.scan_token().unwrap();
        assert!(matches!(token, Token::Redirect(RedirectOp::Append)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new(">a");
        let token = lexer.scan_token().unwrap();
        assert!(matches!(token, Token::Redirect(RedirectOp::Output)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("a>");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a"));
        let token = lexer.scan_token().unwrap();
        assert!(matches!(token, Token::Redirect(RedirectOp::Output)));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }

    #[test]
    fn test_pipe() {
        let mut lexer = Lexer::new("|");
        let token = lexer.scan_token().unwrap();
        assert!(matches!(token, Token::Pipe));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);

        let mut lexer = Lexer::new("a | b");
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("a"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert!(matches!(token, Token::Pipe));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Whitespace);
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, token_word_literal!("b"));
        let token = lexer.scan_token().unwrap();
        assert_eq!(token, Token::Eof);
    }
}
