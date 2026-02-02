use std::collections::HashMap;
use std::env;
use std::fs::{OpenOptions, read_to_string};
use std::io::Write;

use crate::context::ExecutionContext;
use crate::expand::expand_path;
use crate::shell::{ExecError, ExecStatus};

pub trait Command {
    fn name(&self) -> &'static str;
    fn execute(&self, args: &[&str], ctx: &mut ExecutionContext) -> Result<ExecStatus, ExecError>;
}

pub struct Builtins {
    commands: HashMap<String, Box<dyn Command>>,
}

impl Builtins {
    pub fn new() -> Self {
        Self {
            commands: HashMap::new(),
        }
    }

    pub fn register<C: Command + 'static>(&mut self, cmd: C) {
        self.commands.insert(cmd.name().to_string(), Box::new(cmd));
    }

    pub fn get(&self, cmd: &str) -> Option<&dyn Command> {
        self.commands.get(cmd).map(|b| b.as_ref())
    }

    pub fn iter_keys(&self) -> impl Iterator<Item = &String> {
        self.commands.keys()
    }
}

impl Default for Builtins {
    fn default() -> Self {
        Self::new()
    }
}

impl Iterator for Builtins {
    type Item = &'static str;

    fn next(&mut self) -> Option<Self::Item> {
        todo!()
    }
}

pub struct Echo;

impl Command for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }

    fn execute(&self, args: &[&str], ctx: &mut ExecutionContext) -> Result<ExecStatus, ExecError> {
        writeln!(ctx.stdout, "{}", args.join(" "))?;
        Ok(ExecStatus::Continue(0))
    }
}

pub struct Exit;

impl Command for Exit {
    fn name(&self) -> &'static str {
        "exit"
    }

    fn execute(
        &self,
        _args: &[&str],
        _ctx: &mut ExecutionContext,
    ) -> Result<ExecStatus, ExecError> {
        Ok(ExecStatus::Exit(0))
    }
}

pub struct Pwd;

impl Command for Pwd {
    fn name(&self) -> &'static str {
        "pwd"
    }

    fn execute(&self, _args: &[&str], ctx: &mut ExecutionContext) -> Result<ExecStatus, ExecError> {
        writeln!(ctx.stdout, "{}", env::current_dir()?.display())?;
        Ok(ExecStatus::Continue(0))
    }
}

pub struct Cd;

impl Command for Cd {
    fn name(&self) -> &'static str {
        "cd"
    }

    fn execute(&self, args: &[&str], _ctx: &mut ExecutionContext) -> Result<ExecStatus, ExecError> {
        let destination = match expand_path(&env::current_dir().unwrap(), args[0]) {
            Ok(destination) => destination,
            Err(_) => {
                return Err(ExecError::Other(format!(
                    "cd: {}: Can't expand path",
                    args[0]
                )));
            }
        };

        if !destination.exists() {
            return Err(ExecError::Other(format!(
                "cd: {}: No such file or directory",
                destination.display()
            )));
        }
        if !destination.is_dir() {
            return Err(ExecError::Other("Not a directory".to_string()));
        }

        env::set_current_dir(destination)?;
        Ok(ExecStatus::Continue(0))
    }
}

pub struct History;

struct HistoryArg<'a> {
    read: bool,
    write: bool,
    append: bool,
    target: Option<&'a str>,
}

impl<'a> HistoryArg<'a> {
    fn parse(args: &[&'a str]) -> Result<Self, ExecError> {
        let mut read = false;
        let mut write = false;
        let mut append = false;
        let mut target = None;

        for &arg in args {
            match arg {
                "-r" => read = true,
                "-w" => write = true,
                "-a" => append = true,
                _ => {
                    if target.is_some() {
                        return Err(ExecError::Other(format!("Unexpected argument: {}", arg)));
                    }
                    target = Some(arg);
                }
            }
        }

        Ok(Self {
            read,
            write,
            append,
            target,
        })
    }
}

fn read_history_file(ctx: &mut ExecutionContext, filename: &str) -> Result<(), ExecError> {
    let content = read_to_string(filename).map_err(|err| ExecError::Other(err.to_string()))?;
    let lines = content.lines().map(|s| s.to_string()).collect::<Vec<_>>();
    ctx.history.borrow_mut().append(lines);
    Ok(())
}

fn write_history_file(
    ctx: &mut ExecutionContext,
    filename: &str,
    append: bool,
) -> Result<(), ExecError> {
    let lines = if append {
        ctx.history.borrow().unsaved().to_vec()
    } else {
        ctx.history
            .borrow()
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    };

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(!append)
        .append(append)
        .open(filename)
        .map_err(|err| ExecError::Other(err.to_string()))?;

    for line in lines {
        writeln!(file, "{}", line).map_err(|err| ExecError::Other(err.to_string()))?;
    }

    if append {
        ctx.history.borrow_mut().mark_saved();
    }

    Ok(())
}

fn print_history(ctx: &mut ExecutionContext, count: usize) -> Result<(), ExecError> {
    let borrowed = ctx.history.borrow();
    let slice = borrowed.tail(count);
    let start_index = borrowed.len() - slice.len();

    for (i, line) in slice.iter().enumerate() {
        writeln!(ctx.stdout, "{:>5}  {}", start_index + i + 1, line)?;
    }

    Ok(())
}

impl Command for History {
    fn name(&self) -> &'static str {
        "history"
    }

    fn execute(&self, args: &[&str], ctx: &mut ExecutionContext) -> Result<ExecStatus, ExecError> {
        let parsed = HistoryArg::parse(args)?;

        if parsed.read {
            if let Some(filename) = parsed.target {
                read_history_file(ctx, filename)?;
                return Ok(ExecStatus::Continue(0));
            } else {
                return Err(ExecError::Other("-r expects a <file>".into()));
            }
        }

        if parsed.write || parsed.append {
            if let Some(filename) = parsed.target {
                write_history_file(ctx, filename, parsed.append)?;
                return Ok(ExecStatus::Continue(0));
            } else {
                return Err(ExecError::Other(
                    if parsed.write {
                        "-w expectes a <file>"
                    } else {
                        "-a expectes a <file>"
                    }
                    .into(),
                ));
            }
        }

        let count = match parsed.target.map(|s| s.parse::<usize>()) {
            Some(Ok(n)) => n,
            Some(Err(e)) => return Err(ExecError::Other(e.to_string())),
            None => ctx.history.borrow().len(),
        };

        print_history(ctx, count)?;

        Ok(ExecStatus::Continue(0))
    }
}
