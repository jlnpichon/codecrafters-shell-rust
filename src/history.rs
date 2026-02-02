use std::{
    fs::{OpenOptions, read_to_string},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Default, Clone, Debug)]
pub struct History {
    entries: Vec<String>,
    cursor: Option<usize>,
    last_saved_index: usize,
    path: Option<PathBuf>,
}

impl History {
    pub fn new_in_memory() -> Self {
        Self {
            entries: Vec::new(),
            cursor: None,
            last_saved_index: 0,
            path: None,
        }
    }

    pub fn from_file<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let path = path.as_ref().to_path_buf();

        let content = match read_to_string(&path) {
            Ok(c) => c,
            Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(err.into()),
        };

        let mut entries = Vec::new();

        content
            .lines()
            .for_each(|line| entries.push(line.to_string()));

        Ok(Self {
            entries,
            path: Some(path),
            ..Default::default()
        })
    }

    pub fn save(&mut self) -> anyhow::Result<()> {
        if let Some(path) = &self.path {
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(path)?;
            for entry in &self.entries {
                writeln!(file, "{entry}")?;
            }
        }
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &String> {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.len() == 0
    }

    pub fn tail(&self, count: usize) -> &[String] {
        let len = self.entries.len();
        let start = len.saturating_sub(count);
        &self.entries[start..]
    }

    pub fn unsaved(&self) -> &[String] {
        &self.entries[self.last_saved_index..]
    }

    pub fn mark_saved(&mut self) {
        self.last_saved_index = self.entries.len();
    }

    pub fn push(&mut self, line: String) {
        self.entries.push(line)
    }

    pub fn reset(&mut self) {
        self.cursor = None;
    }

    pub fn prev(&mut self) -> Option<&str> {
        if self.entries.is_empty() {
            return None;
        }

        let index = self.cursor.unwrap_or(self.entries.len()).saturating_sub(1);

        self.cursor = Some(index);
        self.entries.get(index).map(|s| s.as_str())
    }

    pub fn next_entry(&mut self) -> Option<&str> {
        if self.entries.is_empty() {
            return None;
        }

        let i = self.cursor?;

        if i + 1 >= self.entries.len() {
            self.cursor = None;
            return None;
        }

        self.cursor = Some(i + 1);
        Some(&self.entries[i + 1])
    }

    pub fn append(&mut self, mut lines: Vec<String>) {
        self.entries.append(&mut lines);
    }
}
