//! `ArgvError`, why a list of words is not a command, in words that never hold one of them.

use std::fmt;

/// Why a list is not a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgvError {
    Empty,
    BlankProgram,
    Nul,
}

impl fmt::Display for ArgvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => r#"a command is empty (expected: ["program", "argument", …])"#,
            Self::BlankProgram => "a command's program is blank",
            Self::Nul => "an argument of a command holds a NUL",
        })
    }
}

impl std::error::Error for ArgvError {}
