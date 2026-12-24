//! `Variant`, the values a prompt property takes.

/// The values a prompt property takes; the bus layer converts D-Bus variants to these and back.
#[derive(Clone, PartialEq)]
pub enum Variant {
    Str(String),
    Bool(bool),
    Int(i32),
}
