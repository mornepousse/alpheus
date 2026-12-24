//! `Effect`, what an event of the stream asks of the session.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    Changed,
    Reread,
}
