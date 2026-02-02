use std::{
    cell::RefCell,
    env::VarError,
    fs::OpenOptions,
    io::{self, PipeReader},
    path::{Path, PathBuf},
    process,
    rc::Rc,
};

use is_executable::IsExecutable;

use crate::{
    command::{self, Builtins},
    completer::{Completer, Completion},
    context::{ExecutionContext, IO},
    editor::{LineEditor, LineEvent, W},
    history,
    parser::{
        AstCommand, AstPipeline, AstWord, ParseError, Subst, parse_pipeline,
        token::{Number, RedirectOp},
    },
};

pub struct Shell {
    builtins: Builtins,
    completer: Completer,
    completion_state: CompletionState,
    line_editor: LineEditor<W>,
    running_children: Vec<process::Child>,
    history: Rc<RefCell<history::History>>,
    last_exit_code: i32,
}

pub enum ExecStatus {
    Continue(i32),
    Exit(i32),
}

#[derive(thiserror::Error, Debug)]
pub enum ExecError {
    #[error("{0}: command not found")]
    UnknownCommand(String),

    #[error("parse error")]
    Parse(#[from] ParseError),

    #[error("io error")]
    IO(#[from] io::Error),

    #[error("{0}")]
    Other(String),
}

enum CompletionState {
    Idle,
    Pending { candidates: Vec<Completion> },
}

impl Shell {
    pub fn new() -> anyhow::Result<Self> {
        let mut builtins = Builtins::new();

        builtins.register(command::Cd);
        builtins.register(command::Echo);
        builtins.register(command::Exit);
        builtins.register(command::History);
        builtins.register(command::Pwd);

        let keys = builtins
            .iter_keys()
            .map(|s| s.to_owned())
            .collect::<Vec<String>>();
        let keys = keys.iter().map(|s| s.as_str()).collect::<Vec<&str>>();

        let history = match std::env::var("HISTFILE") {
            Ok(histfile) => history::History::from_file(histfile)?,
            Err(VarError::NotPresent) => history::History::new_in_memory(),
            Err(err) => return Err(err.into()),
        };

        Ok(Self {
            builtins,
            completer: Completer::new(&keys)?,
            completion_state: CompletionState::Idle,
            line_editor: LineEditor::new("$ ")?,
            running_children: Vec::new(),
            history: Rc::new(RefCell::new(history)),
            last_exit_code: 0,
        })
    }

    pub fn run(mut self) -> anyhow::Result<()> {
        loop {
            let line = self.line_editor.readline()?;
            match line {
                LineEvent::Submit(line) => {
                    match self.execute(&line) {
                        Ok(status) => match status {
                            ExecStatus::Continue(exit_code) => self.last_exit_code = exit_code,
                            ExecStatus::Exit(_) => break,
                        },
                        Err(err) => self.line_editor.print_line(&err.to_string())?,
                    };
                    self.history.borrow_mut().reset();
                }
                LineEvent::CompletionRequest { buffer, cursor } => {
                    self.handle_completion_request(buffer, cursor)?
                }
                LineEvent::CtrlC => {
                    self.line_editor.print("^C")?;
                    break;
                }
                LineEvent::CtrlD => {
                    self.line_editor.print("^D")?;
                    break;
                }
                LineEvent::HistoryPrev => {
                    if let Some(line) = self.history.borrow_mut().prev() {
                        self.line_editor.replace_line(line)?;
                    }
                }
                LineEvent::HistoryNext => {
                    match self.history.borrow_mut().next_entry() {
                        Some(line) => self.line_editor.replace_line(line)?,
                        None => self.line_editor.clear_line()?,
                    };
                }
            };
        }

        self.history.borrow_mut().save()?;

        Ok(())
    }

    fn execute(&mut self, input: &str) -> Result<ExecStatus, ExecError> {
        self.history.borrow_mut().push(input.to_string());
        let pipeline = parse_pipeline(input)?;
        self.execute_pipeline(pipeline)
    }

    fn execute_pipeline(&mut self, pipeline: AstPipeline) -> Result<ExecStatus, ExecError> {
        let mut last_child_exit_code = 0;
        let mut previous_reader: Option<PipeReader> = None;

        for (i, command) in pipeline.commands.iter().enumerate() {
            let is_last = i == pipeline.commands.len() - 1;

            let (reader, writer) = if !is_last {
                let (r, w) = io::pipe()?;
                (Some(r), Some(w))
            } else {
                (None, None)
            };

            let stdin = match previous_reader.take() {
                Some(r) => IO::PipeReader(r),
                None => IO::Inherit,
            };

            let stdout = match writer {
                Some(w) => IO::PipeWriter(w),
                None => IO::Inherit,
            };

            // Not piped by default
            let stderr = IO::Inherit;

            let io = resolve_redirection(
                command,
                ResolvedIO {
                    stdin,
                    stdout,
                    stderr,
                },
            )?;

            match self.spawn_command(command, io) {
                Ok(ExecStatus::Exit(_)) => return Ok(ExecStatus::Exit(1)),
                Ok(_) => (),
                Err(err) => self.line_editor.print_line(&err.to_string()).unwrap(),
            }

            previous_reader = reader;
        }

        let children_len = self.running_children.len();
        for (i, child) in self.running_children.iter_mut().enumerate() {
            let status = child.wait()?;
            if i == children_len - 1 {
                last_child_exit_code = status.code().unwrap_or(1);
            }
        }

        self.running_children.clear();

        Ok(ExecStatus::Continue(last_child_exit_code))
    }

    fn handle_completion_request(&mut self, buffer: String, cursor: usize) -> anyhow::Result<()> {
        match &mut self.completion_state {
            CompletionState::Idle => {
                let candidates = self.complete_at(&buffer, cursor);

                match candidates.len() {
                    // No match: ring the terminal bell
                    0 => self.line_editor.bell()?,

                    // Single match: complete fully and append a trailing space
                    1 => self.line_editor.apply_completion(&candidates[0], true)?,

                    // Multiple matches: try longest common prefix first
                    _ => {
                        if let Some(lcp) =
                            longest_common_prefix(candidates.iter().map(|c| c.text.as_str()))
                            // Avoid applying a no-op completion
                            && lcp != buffer
                        {
                            self.line_editor.apply_completion(
                                &Completion {
                                    start: candidates[0].start,
                                    end: candidates[0].end,
                                    text: lcp.to_string(),
                                },
                                false,
                            )?
                        } else {
                            // No further common prefix: switch to pending state
                            // and wait for a second TAB to display all candidates
                            self.line_editor.bell()?;
                            self.completion_state = CompletionState::Pending { candidates };
                        }
                    }
                }
            }
            CompletionState::Pending { candidates, .. } => {
                // Second TAB:display all candidates in lexicographic order
                candidates.sort_by(|a, b| a.text.cmp(&b.text));

                self.line_editor.show_candidates(candidates)?;

                // After displaying candidates, complete the longest common prefix
                // (if any) without adding a trailing space
                if let Some(lcp) = longest_common_prefix(candidates.iter().map(|c| c.text.as_str()))
                {
                    self.line_editor.apply_completion(
                        &Completion {
                            start: candidates[0].start,
                            end: candidates[0].end,
                            text: lcp.to_string(),
                        },
                        false,
                    )?;
                }

                self.completion_state = CompletionState::Idle;
            }
        }
        Ok(())
    }

    fn spawn_command(&mut self, cmd: &AstCommand, io: ResolvedIO) -> Result<ExecStatus, ExecError> {
        let resolved_args = self.astwords_to_strings(&cmd.args);
        let arg0 = self.resolve_word(&cmd.name);
        let args = resolved_args
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<&str>>();

        if arg0.eq_ignore_ascii_case("type") {
            self.type_command(&args).unwrap();
            return Ok(ExecStatus::Continue(0));
        }

        if let Some(builtin) = self.builtin_lookup(&arg0) {
            let mut ctx = ExecutionContext {
                stdin: io.stdin.into_read(),
                stdout: io.stdout.into_write(),
                stderr: io.stderr.into_write(),
                history: Rc::clone(&self.history),
            };
            return builtin.execute(&args, &mut ctx);
        }

        match resolve_command(&arg0) {
            Some(cmd) => {
                let child = process::Command::new(cmd.file_name().unwrap())
                    .args(&args)
                    .stdin(io.stdin.for_command())
                    .stdout(io.stdout.for_command())
                    .stderr(io.stderr.for_command())
                    .spawn()
                    .unwrap();

                self.running_children.push(child);
                Ok(ExecStatus::Continue(0))
            }
            None => Err(ExecError::UnknownCommand(arg0.to_string())),
        }
    }

    fn type_command(&mut self, cmd: &[&str]) -> anyhow::Result<()> {
        if self.builtins.get(cmd[0]).is_some() || cmd[0].eq_ignore_ascii_case("type") {
            self.line_editor
                .print_line(&format!("{} is a shell builtin", cmd[0]))
        } else if let Some(path) = resolve_command(cmd[0]) {
            self.line_editor
                .print_line(&format!("{} is {}", cmd[0], path.display()))
        } else {
            self.line_editor
                .print_line(&format!("{}: not found", cmd[0]))
        }
    }

    fn builtin_lookup(&self, cmd: &str) -> Option<&dyn command::Command> {
        if let Some(builtin) = self.builtins.get(cmd) {
            return Some(builtin);
        }
        None
    }

    pub fn complete_at(&self, buffer: &str, cursor: usize) -> Vec<Completion> {
        self.completer.complete_at(buffer, cursor)
    }

    fn astwords_to_strings(&mut self, words: &[AstWord]) -> Vec<String> {
        words.iter().map(|w| self.resolve_word(w)).collect()
    }

    fn resolve_word(&self, word: &AstWord) -> String {
        match word {
            AstWord::String(s) => s.clone(),
            AstWord::Substitution(subst) => match subst {
                Subst::Variable(var) | Subst::VariableBraced(var) => match var.as_str() {
                    "?" => self.last_exit_code.to_string(),
                    _ => std::env::var(var).unwrap_or_default(),
                },
                Subst::Command(_tokens) => todo!(),
            },
        }
    }
}

fn resolve_command(cmd: &str) -> Option<PathBuf> {
    let path = std::env::var("PATH").unwrap_or_default();

    for p in path.split(':') {
        let full_path = Path::new(p).join(cmd);
        if full_path.exists() && full_path.is_executable() {
            return Some(full_path);
        }
    }

    None
}

pub struct ResolvedIO {
    pub stdin: IO,
    pub stdout: IO,
    pub stderr: IO,
}

impl Default for ResolvedIO {
    fn default() -> Self {
        Self {
            stdin: IO::Inherit,
            stdout: IO::Inherit,
            stderr: IO::Inherit,
        }
    }
}

fn resolve_redirection(command: &AstCommand, mut io: ResolvedIO) -> Result<ResolvedIO, ExecError> {
    match &command.redirect {
        Some(r) => match r.op {
            RedirectOp::Output | RedirectOp::Append => {
                let (append, truncate) = match r.op {
                    RedirectOp::Output => (false, true),
                    RedirectOp::Append => (true, false),
                    _ => unreachable!(),
                };
                let filename = match r.target.as_ref() {
                    AstWord::String(filename) => filename,
                    AstWord::Substitution(_) => unimplemented!(),
                };

                let file = OpenOptions::new()
                    .create(true)
                    .truncate(truncate)
                    .append(append)
                    .write(true)
                    .open(filename)?;

                match r.fd {
                    Some(Number::Int(i)) => match i {
                        1 => io.stdout = IO::File(file),
                        2 => io.stderr = IO::File(file),
                        _ => {}
                    },
                    Some(Number::Float(_)) => panic!("Internal error: fd can't be a Number:Float"),
                    None => io.stdout = IO::File(file),
                };

                Ok(io)
            }
            RedirectOp::Input => {
                todo!()
            }
        },
        None => Ok(io),
    }
}

/*
fn resolve_redirection(redirect: &Option<Redirect>) -> Result<ResolvedIO, String> {
    match redirect {
        Some(redirect) => match redirect.op {
            RedirectOp::Output | RedirectOp::Append => {
                let (append, truncate) = match redirect.op {
                    RedirectOp::Output => (false, true),
                    RedirectOp::Append => (true, false),
                    _ => unreachable!(),
                };
                let filename = match redirect.target.as_ref() {
                    AstWord::String(filename) => filename,
                    AstWord::Substitution(_) => unimplemented!(),
                };

                let file = OpenOptions::new()
                    .create(true)
                    .truncate(truncate)
                    .append(append)
                    .write(true)
                    .open(filename)
                    .map_err(|e| e.to_string())?;

                let (stdout, stderr) = match redirect.fd {
                    Some(Number::Int(i)) => match i {
                        1 => (OutputTarget::File(file), OutputTarget::Inherit),
                        2 => (OutputTarget::Inherit, OutputTarget::File(file)),
                        _ => (OutputTarget::Inherit, OutputTarget::Inherit),
                    },
                    Some(Number::Float(_)) => panic!("Internal error: fd can't be a Number:Float"),
                    None => (OutputTarget::File(file), OutputTarget::Inherit),
                };

                Ok(ResolvedIO {
                    stdin: InputTarget::Inherit,
                    stdout,
                    stderr,
                })
            }
            _ => unimplemented!(),
        },
        None => Ok(ResolvedIO {
            stdin: InputTarget::Inherit,
            stdout: OutputTarget::Inherit,
            stderr: OutputTarget::Inherit,
        }),
    }
}
*/

fn longest_common_prefix<'a, I>(strings: I) -> Option<&'a str>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut iter = strings.into_iter();

    let first = iter.next()?;
    let mut prefix_len = first.len();

    for s in iter {
        let max = prefix_len.min(s.len());
        let mut i = 0;

        while i < max && first.as_bytes()[i] == s.as_bytes()[i] {
            i += 1
        }

        prefix_len = i;
        if prefix_len == 0 {
            break;
        }
    }

    Some(&first[..prefix_len])
}
