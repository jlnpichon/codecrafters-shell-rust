mod bracketed_paste;
mod raw_mode;

use crossterm::{
    QueueableCommand, cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    style::Print,
    terminal::{Clear, ClearType},
};
use std::io::{self, Write};

use crate::{
    completer::Completion,
    editor::{bracketed_paste::BracketedPasteGuard, raw_mode::RawModeGuard},
};

pub enum LineEvent {
    Submit(String),
    CompletionRequest { buffer: String, cursor: usize },
    CtrlC,
    CtrlD,
    HistoryPrev,
    HistoryNext,
}

pub type W = io::BufWriter<io::Stdout>;

pub struct LineEditor<W> {
    stdout: W,
    raw_mode: RawModeGuard,
    bracketed_paste: BracketedPasteGuard,
    buffer: String,
    cursor: usize,
    prompt: String,
}

impl LineEditor<W> {
    pub fn new(prompt: impl Into<String>) -> anyhow::Result<Self> {
        Ok(Self {
            stdout: io::BufWriter::new(io::stdout()),
            raw_mode: RawModeGuard::default(),
            bracketed_paste: BracketedPasteGuard::default(),
            buffer: String::new(),
            cursor: 0,
            prompt: prompt.into(),
        })
    }

    pub fn readline(&mut self) -> anyhow::Result<LineEvent> {
        self.bracketed_paste.enter()?;
        self.raw_mode.enter()?;

        self.repaint()?;

        loop {
            if let Event::Key(key_event) = event::read()? {
                if is_ctrl_c(&key_event) {
                    self.stdout.queue(cursor::MoveToColumn(0))?.flush()?;
                    self.bracketed_paste.exit()?;
                    self.raw_mode.exit()?;
                    return Ok(LineEvent::CtrlC);
                }
                if is_ctrl_d(&key_event) {
                    self.stdout.queue(cursor::MoveToColumn(0))?.flush()?;
                    self.bracketed_paste.exit()?;
                    self.raw_mode.exit()?;
                    return Ok(LineEvent::CtrlD);
                }
                if is_enter(&key_event) {
                    self.stdout
                        .queue(Print('\n'))?
                        .queue(cursor::MoveToColumn(0))?
                        .flush()?;
                    self.bracketed_paste.exit()?;
                    self.raw_mode.exit()?;
                    self.cursor = 0;

                    let event = LineEvent::Submit(self.buffer.trim().to_string());
                    self.buffer.clear();
                    return Ok(event);
                }

                match key_event.code {
                    KeyCode::Char(c) => {
                        self.buffer.insert(self.cursor, c);
                        self.cursor += 1;
                        self.repaint()?
                    }
                    KeyCode::Tab => {
                        return Ok(LineEvent::CompletionRequest {
                            buffer: self.buffer.clone(),
                            cursor: self.buffer.len() - 1,
                        });
                    }
                    KeyCode::Up => return Ok(LineEvent::HistoryPrev),
                    KeyCode::Down => return Ok(LineEvent::HistoryNext),
                    KeyCode::Backspace => self.backspace()?,
                    KeyCode::Left => self.move_left()?,
                    KeyCode::Right => self.move_right()?,
                    _ => {}
                }
            }
        }
    }

    pub fn backspace(&mut self) -> anyhow::Result<()> {
        if self.cursor == 0 {
            return Ok(());
        }
        self.buffer.remove(self.cursor);
        self.move_left()
    }

    pub fn move_left(&mut self) -> anyhow::Result<()> {
        self.cursor = self.cursor.saturating_sub(1);
        self.repaint()
    }

    pub fn move_right(&mut self) -> anyhow::Result<()> {
        self.cursor = self.cursor.saturating_add(1).clamp(0, self.buffer.len());
        self.repaint()
    }

    pub fn bell(&mut self) -> anyhow::Result<()> {
        Ok(self.stdout.queue(Print("\x07"))?.flush()?)
    }

    pub fn print(&mut self, line: &str) -> anyhow::Result<()> {
        self.stdout.queue(Print(line))?.flush()?;
        self.repaint()
    }

    pub fn print_line(&mut self, line: &str) -> anyhow::Result<()> {
        self.stdout
            .queue(Print(line))?
            .queue(Print("\r\n"))?
            .flush()?;
        self.repaint()
    }

    pub fn clear_line(&mut self) -> anyhow::Result<()> {
        self.buffer.clear();
        self.cursor = 0;
        self.repaint()
    }

    pub fn replace_line(&mut self, line: &str) -> anyhow::Result<()> {
        self.buffer = line.to_string();
        self.cursor = self.buffer.len();
        self.repaint()
    }

    pub fn show_candidates(&mut self, candidates: &[Completion]) -> anyhow::Result<()> {
        self.stdout.queue(Print("\r\n"))?;
        for (i, candidate) in candidates.iter().enumerate() {
            if i != 0 {
                self.stdout.queue(Print("  "))?;
            }
            self.stdout.queue(Print(&candidate.text))?;
        }
        Ok(self.stdout.queue(Print("\r\n"))?.flush()?)
    }

    fn repaint(&mut self) -> anyhow::Result<()> {
        Ok(self
            .stdout
            .queue(cursor::MoveToColumn(0))?
            .queue(Clear(ClearType::CurrentLine))?
            .queue(Print(&self.prompt))?
            .queue(Print(&self.buffer))?
            .queue(cursor::MoveToColumn(
                (self.prompt.len() + self.cursor) as u16,
            ))?
            .flush()?)
    }

    pub fn apply_completion(&mut self, completion: &Completion, space: bool) -> anyhow::Result<()> {
        self.buffer
            .replace_range(completion.start..completion.end, &completion.text);
        if space {
            self.buffer.push(' ');
        }

        self.repaint()
    }
}

fn is_ctrl_c(event: &KeyEvent) -> bool {
    event.code == KeyCode::Char('c') && event.modifiers.contains(KeyModifiers::CONTROL)
}

fn is_ctrl_d(event: &KeyEvent) -> bool {
    event.code == KeyCode::Char('d') && event.modifiers.contains(KeyModifiers::CONTROL)
}

fn is_enter(event: &KeyEvent) -> bool {
    (event.code == KeyCode::Char('j') && event.modifiers.contains(KeyModifiers::CONTROL))
        || event.code == KeyCode::Enter
}
