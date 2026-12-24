//! `ReportError`, a journal error as the bug report lists it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportError {
    /// "21:02:11".
    pub time: String,
    pub ident: String,
    pub message: String,
}
