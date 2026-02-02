use crossterm::{event, execute};

#[derive(Debug, Default)]
pub struct BracketedPasteGuard {
    active: bool,
}

impl BracketedPasteGuard {
    pub fn enter(&mut self) -> anyhow::Result<()> {
        execute!(std::io::stdout(), event::EnableBracketedPaste)?;
        self.active = true;
        Ok(())
    }

    pub fn exit(&mut self) -> anyhow::Result<()> {
        execute!(std::io::stdout(), event::DisableBracketedPaste)?;
        self.active = false;
        Ok(())
    }
}

impl Drop for BracketedPasteGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = execute!(std::io::stdout(), event::DisableBracketedPaste);
        }
    }
}
