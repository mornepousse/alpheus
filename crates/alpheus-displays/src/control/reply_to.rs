//! `ReplyTo`, the request an answer of the controller is for.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyTo {
    Try,
}
