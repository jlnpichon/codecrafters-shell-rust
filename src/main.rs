use codecrafters_shell::Shell;

fn main() -> anyhow::Result<()> {
    let shell = Shell::new()?;
    shell.run()?;

    Ok(())
}
