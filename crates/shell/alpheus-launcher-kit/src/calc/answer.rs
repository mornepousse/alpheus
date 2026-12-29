//! `Answer`, a successful result of the calculator and how it is shown.

/// A successful result: the decimal text, and the hex and binary forms when
/// the input was written in another base and the result is a non-negative integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub bases: Option<(String, String)>,
}

impl Answer {
    /// `= 256`, or `= 256 · 0x100 · 0b100000000` with bases.
    pub fn shown(&self) -> String {
        match &self.bases {
            Some((hex, bin)) => format!("= {} · {hex} · {bin}", self.text),
            None => format!("= {}", self.text),
        }
    }
}
