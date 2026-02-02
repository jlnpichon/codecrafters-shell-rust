use std::{
    cell::RefCell,
    fs::File,
    io::{PipeReader, PipeWriter, Read, Write},
    process::Stdio,
    rc::Rc,
};

use crate::history::History;

pub enum IO {
    Inherit,
    File(File),
    PipeReader(PipeReader),
    PipeWriter(PipeWriter),
}

#[derive(Debug)]
pub struct Redirection {
    pub stdin: Option<File>,
    pub stdout: Option<File>,
}

pub struct ExecutionContext {
    pub stdin: Box<dyn Read>,
    pub stdout: Box<dyn Write>,
    pub stderr: Box<dyn Write>,

    pub history: Rc<RefCell<History>>,
}

impl IO {
    pub fn for_command(&self) -> Stdio {
        match self {
            IO::File(f) => Stdio::from(f.try_clone().unwrap()),
            IO::Inherit => Stdio::inherit(),
            IO::PipeReader(reader) => Stdio::from(reader.try_clone().unwrap()),
            IO::PipeWriter(writer) => Stdio::from(writer.try_clone().unwrap()),
        }
    }

    pub fn into_write(self) -> Box<dyn Write> {
        match self {
            IO::File(f) => Box::new(f),
            IO::Inherit => Box::new(std::io::stdout()),
            IO::PipeReader(_) => unreachable!("wrong IO type"),
            IO::PipeWriter(writer) => Box::new(writer),
        }
    }

    pub fn into_read(self) -> Box<dyn Read> {
        match self {
            IO::File(f) => Box::new(f),
            IO::Inherit => Box::new(std::io::stdin()),
            IO::PipeReader(reader) => Box::new(reader),
            IO::PipeWriter(_) => unreachable!("wrong IO type"),
        }
    }
}
