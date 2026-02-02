![CI](https://github.com/jlnpichon/codecrafters-shell-rust/actions/workflows/ci.yml/badge.svg)
![Rust](https://img.shields.io/badge/rust-stable-orange)
![License](https://img.shields.io/badge/license-MIT-blue)

# Codecrafters Shell in Rust

A minimal, Unix-like shell implemented in Rust as part of the
[Codecrafters](https://codecrafters.io) challenge series.  
This project focuses on building a fully functional shell with support for:

- Command execution (built-in and external)
- Pipelines (`|`) and I/O redirection (`>`, `>>`, `<`)
- Command history with persistent storage
- Tab completion
- Basic line editing

## Features

- **Built-in commands**: `cd`, `echo`, `exit`, `history`, `pwd`, `type`
- **History management**: Load/save command history from/to a file
- **Line editor**: Handles line input, arrow keys, and tab completion
- **Pipeline support**: Execute commands with piping and redirection
- **Cross-platform**: Written in Rust with minimal dependencies

## Installation

```bash
git clone git@github.com:jlnpichon/codecrafters-shell-rust.git
cd codecrafters-shell-rust
cargo build --release

```

## Run

```bash
cargo run --release
```

## Usage

```bash
$ echo hello world
hello world

$ history -a history.txt   # Append new commands to file
$ history -r history.txt   # Read commands from file
$ ls | grep main.rs > result.txt # Pipeline and redirections
```
