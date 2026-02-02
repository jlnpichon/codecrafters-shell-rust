mod command;
mod completer;
mod context;
mod editor;
mod expand;
mod history;
mod parser;
mod shell;
use crate::shell::Shell;

fn main() -> anyhow::Result<()> {
    let shell = Shell::new()?;
    shell.run()?;

    Ok(())
}
