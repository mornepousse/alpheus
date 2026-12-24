//! `Tone`, how a span of the card's text is inked.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Title,
    Text,
    Dim,
    Error,
    Selected,
}
