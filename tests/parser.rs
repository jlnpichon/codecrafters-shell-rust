use codecrafters_shell::parser::{
    AstCommand, AstPipeline, AstWord, Parser, Redirect,
    token::{Number, RedirectOp},
};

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
