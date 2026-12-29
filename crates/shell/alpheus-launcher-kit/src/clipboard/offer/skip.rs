//! `Skip`, why an offer is not kept.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    Sensitive,
    Own,
    Quiet,
    NoText,
}
