use std::env;
use std::path::{Component, Path, PathBuf};

fn expand_tilde(s: &str) -> Option<String> {
    if s == "~" {
        return env::var("HOME").ok();
    }

    if let Some(rest) = s.strip_prefix("~/") {
        let home = env::var("HOME").ok()?;
        return Some(format!("{home}/{rest}"));
    }

    None
}

fn expand_vars(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '$' {
            let mut name = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_ascii_alphanumeric() {
                    name.push(ch);
                    chars.next();
                } else {
                    break;
                }
            }

            if let Ok(val) = env::var(&name) {
                out.push_str(&val);
            }
        } else {
            out.push(c);
        }
    }

    out
}

fn normalize_path(cwd: &Path, input: PathBuf) -> PathBuf {
    let path = if input.is_absolute() {
        input.to_path_buf()
    } else {
        cwd.join(input)
    };

    let mut components = Vec::new();

    for component in path.components() {
        match component {
            Component::ParentDir => {
                if let Some(last) = components.last()
                    && *last != Component::RootDir
                {
                    components.pop();
                }
            }
            Component::CurDir => {}
            other => components.push(other),
        }
    }

    components.iter().collect()
}

pub fn expand_path(cwd: &Path, input: &str) -> anyhow::Result<PathBuf> {
    let s = expand_tilde(input).unwrap_or_else(|| input.to_string());
    let s = expand_vars(&s);

    let path = PathBuf::from(s);

    Ok(normalize_path(cwd, path))
}
