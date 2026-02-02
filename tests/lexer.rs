use codecrafters_shell::parser::{
    Subst,
    lexer::{Lexer, LexerError},
    token::{Number, RedirectOp, Token, WordPart},
};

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
