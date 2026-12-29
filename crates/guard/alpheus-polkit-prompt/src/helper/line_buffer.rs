//! `LineBuffer`, the helper's output joined into lines, bounded.

use crate::helper::line::{HelperLine, parse_line};

/// Longest helper line accepted without a `\n`.
pub const MAX_LINE: usize = 8192;

/// Joins what the helper writes, in whatever pieces, into lines.
pub struct LineBuffer {
    pending: Vec<u8>,
    poisoned: bool,
}

impl LineBuffer {
    pub fn new() -> Self {
        LineBuffer { pending: Vec::new(), poisoned: false }
    }

    /// The complete lines the new bytes finish. Over `MAX_LINE` without a `\n` it yields one
    /// `Failure` and then nothing, ever.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<HelperLine> {
        if self.poisoned {
            return Vec::new();
        }
        let mut lines = Vec::new();
        for &b in bytes {
            if b == b'\n' {
                lines.push(parse_line(&self.pending));
                self.pending.clear();
            } else {
                self.pending.push(b);
                if self.pending.len() > MAX_LINE {
                    self.poisoned = true;
                    self.pending = Vec::new();
                    lines.push(HelperLine::Failure);
                    return lines;
                }
            }
        }
        lines
    }
}

impl Default for LineBuffer {
    fn default() -> Self {
        Self::new()
    }
}
