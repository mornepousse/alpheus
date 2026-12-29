//! `ArgvError`, why a list of words is not a command, in words that never hold one of them.

use crate::exec::error::ExecError;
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
            Self::Empty => "a command is empty (expected: a list such as [program, argument])",
            Self::BlankProgram => "a command's program is blank",
            Self::Nul => "an argument of a command holds a NUL",
        })
    }
}

impl std::error::Error for ArgvError {}

/// The failure of a start that was never tried: no program to find, or words no program can be
/// given (a NUL in a value filled into the command).
impl From<ArgvError> for ExecError {
    fn from(e: ArgvError) -> Self {
        match e {
            ArgvError::Empty | ArgvError::BlankProgram => ExecError::NotFound,
            ArgvError::Nul => ExecError::Io(e.to_string()),
        }
    }
}
