//! `Tone`, the colour a message of the field is drawn in.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// `fg_dim`: checking.
    Dim,
    /// `error`: wrong password, authentication unavailable.
    Error,
}
