//! `Lines`, gpg-agent's lines as they come, bounded.

use std::io;
use std::io::Read;

use crate::protocol::assuan::MAX_LINE;
use crate::protocol::got::Got;

/// Bytes read from stdin at a time.
pub(super) const READ: usize = 1024;

/// gpg-agent's lines as they come, split at `\n` (a `\r` before it dropped). Holds at most
/// `MAX_LINE` bytes and one read: a longer line is dropped as it is read, and bytes past that bound
/// (lines arriving while a card is asked) are dropped.
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
    /// The line in progress passed `MAX_LINE`: it is dropped up to its end.
    skipping: bool,
}

impl Lines {
    /// One read from `r` into the buffer; 0 at the end of the input.
    pub fn fill(&mut self, r: &mut impl Read) -> io::Result<usize> {
        let mut chunk = [0u8; READ];
        let n = loop {
            match r.read(&mut chunk) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => break other?,
            }
        };
        // Lines are held, not served, while a card is asked: past one line and one read, what a
        // peer keeps writing is dropped rather than kept (Assuan sends nothing before the answer).
        let room = (MAX_LINE + READ).saturating_sub(self.buf.len());
        self.buf.extend_from_slice(&chunk[..n.min(room)]);
        Ok(n)
    }

    /// The next whole line, if one is held.
    pub fn next_line(&mut self) -> Option<Got> {
        let Some(end) = self.buf.iter().position(|&b| b == b'\n') else {
            if self.buf.len() > MAX_LINE {
                self.buf.clear();
                self.skipping = true;
            }
            return None;
        };
        let mut line: Vec<u8> = self.buf.drain(..=end).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if std::mem::take(&mut self.skipping) || line.len() > MAX_LINE {
            return Some(Got::TooLong);
        }
        Some(Got::Line(String::from_utf8(line).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())))
    }

    /// Whether the next whole line is `BYE`: gpg-agent ending the run while a card is asked.
    pub fn bye_next(&self) -> bool {
        let Some(end) = self.buf.iter().position(|&b| b == b'\n') else { return false };
        let line = self.buf[..end].strip_suffix(b"\r").unwrap_or(&self.buf[..end]);
        !self.skipping && line.eq_ignore_ascii_case(b"BYE")
    }

    /// Bytes held: a line in progress, or lines not served yet.
    pub fn held(&self) -> usize {
        self.buf.len()
    }
}
