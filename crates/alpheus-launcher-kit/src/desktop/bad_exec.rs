//! `BadExec`, an `Exec` value that is not run, with the reason.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadExec(pub String);
