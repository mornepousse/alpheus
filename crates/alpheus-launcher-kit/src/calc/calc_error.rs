//! `CalcError`, why an expression has no value, in the words the launcher shows.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalcError {
    DivisionByZero,
    Overflow,
    Domain,
    Nesting,
    /// A unit conversion that cannot be done; the message is shown as is.
    Units(String),
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CalcError::DivisionByZero => "division by zero",
            CalcError::Overflow => "overflow",
            CalcError::Domain => "not a real number",
            CalcError::Nesting => "too deeply nested",
            CalcError::Units(message) => message,
        })
    }
}
