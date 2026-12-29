//! `Urgency`, how urgent a notification is.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

impl Urgency {
    /// The `urgency` hint (a byte, or any integer a client sends instead), clamped to 0..=2.
    pub fn from_level(n: i64) -> Urgency {
        match n {
            ..=0 => Urgency::Low,
            1 => Urgency::Normal,
            _ => Urgency::Critical,
        }
    }
}
