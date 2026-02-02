use is_executable::IsExecutable;
use trie_rs::{Trie, TrieBuilder};

use crate::parser::lexer::is_word_terminator;

#[derive(Debug, Clone)]
pub struct Completion {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

pub struct Completer {
    trie: Trie<u8>,
}

impl Completer {
    pub fn new(builtins: &[&str]) -> anyhow::Result<Self> {
        let bins = std::env::var("PATH")
            .unwrap_or_default()
            .split(':')
            .flat_map(|p| std::fs::read_dir(p).ok())
            .flatten()
            .filter_map(|entry| {
                let p = entry.ok()?.path();
                if p.is_file() && p.is_executable() {
                    p.file_name().map(|s| s.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<String>>();

        let mut builder = TrieBuilder::new();

        builtins
            .iter()
            .map(|p| p.to_string())
            .chain(bins)
            .for_each(|entry| {
                builder.push(entry);
            });

        Ok(Self {
            trie: builder.build(),
        })
    }

    pub fn complete_at(&self, buffer: &str, cursor: usize) -> Vec<Completion> {
        let mut start = cursor;
        while start > 0 && !is_word_terminator(buffer.as_bytes()[start - 1] as char) {
            start -= 1;
        }

        let mut end = cursor;
        while end < buffer.len() && !is_word_terminator(buffer.as_bytes()[end] as char) {
            end += 1;
        }

        let word = &buffer[start..end];

        let candidates = self.complete_word(word);

        candidates
            .into_iter()
            .map(|candidate| Completion {
                start,
                end,
                text: candidate,
            })
            .collect()
    }

    fn complete_word(&self, word: &str) -> Vec<String> {
        self.trie.predictive_search(word).collect()
    }
}
