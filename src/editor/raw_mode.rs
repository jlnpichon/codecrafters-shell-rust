use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

#[derive(Debug, Default)]
pub struct RawModeGuard {
    active: bool,
}

impl RawModeGuard {
    pub fn enter(&mut self) -> anyhow::Result<()> {
        enable_raw_mode()?;
        self.active = true;
        Ok(())
    }

    pub fn exit(&mut self) -> anyhow::Result<()> {
        disable_raw_mode()?;
        self.active = false;
        Ok(())
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = disable_raw_mode();
        }
    }
}
