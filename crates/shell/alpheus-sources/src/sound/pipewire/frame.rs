//! `Arrays`, `pw-dump -m`'s output cut into its top-level JSON arrays, each in one reused buffer.

use std::io::{self, BufRead};

/// The most one array may hold (the whole graph is about 600 KB on a workstation): a stream that
/// never closes its array is an error, not memory without end.
const MAX_ARRAY: usize = 64 << 20;
/// The capacity kept between two arrays: only the first dump is big, the deltas are small.
pub(super) const KEEP: usize = 64 << 10;

pub(super) struct Arrays<R> {
    input: R,
    buf: Vec<u8>,
    max: usize,
}

impl<R: BufRead> Arrays<R> {
    pub(super) fn new(input: R) -> Self {
        Self { input, buf: Vec::new(), max: MAX_ARRAY }
    }

    /// The buffer's capacity, for the tests that check it is not kept big.
    #[cfg(test)]
    pub(super) fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    /// Lowers the cap on one array, for the tests that cross it.
    #[cfg(test)]
    pub(super) fn set_max(&mut self, max: usize) {
        self.max = max;
    }

    /// The next top-level array, as the bytes to parse; `None` when the stream ends between two
    /// arrays. An array cut short by the end of the stream, or a first byte that opens no array,
    /// is handed over as it is: the parser refuses it, as it refuses it today.
    pub(super) fn next_array(&mut self) -> io::Result<Option<&[u8]>> {
        self.buf.clear();
        self.buf.shrink_to(KEEP);
        let first = loop {
            let chunk = fill(&mut self.input)?;
            if chunk.is_empty() {
                return Ok(None);
            }
            let blank = chunk.iter().take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r')).count();
            let found = chunk.get(blank).copied();
            self.input.consume(blank);
            if let Some(b) = found {
                break b;
            }
        };
        self.buf.push(first);
        self.input.consume(1);
        if first != b'[' {
            return Ok(Some(&self.buf));
        }
        let (mut depth, mut in_string, mut escaped) = (1usize, false, false);
        loop {
            let chunk = fill(&mut self.input)?;
            if chunk.is_empty() {
                return Ok(Some(&self.buf));
            }
            let mut used = chunk.len();
            for (i, &b) in chunk.iter().enumerate() {
                if in_string {
                    match (escaped, b) {
                        (true, _) => escaped = false,
                        (false, b'\\') => escaped = true,
                        (false, b'"') => in_string = false,
                        _ => {}
                    }
                } else if b == b'"' {
                    in_string = true;
                } else if b == b'[' {
                    depth += 1;
                } else if b == b']' {
                    depth -= 1;
                    if depth == 0 {
                        used = i + 1;
                        break;
                    }
                }
            }
            if self.buf.len() + used > self.max {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "array too long"));
            }
            self.buf.extend_from_slice(&chunk[..used]);
            self.input.consume(used);
            if depth == 0 {
                return Ok(Some(&self.buf));
            }
        }
    }
}

/// `fill_buf`, retrying an interrupted read as `serde_json`'s reader does.
fn fill<R: BufRead>(input: &mut R) -> io::Result<&[u8]> {
    // The borrow checker refuses the retry loop on the returned slice: ask until a read is no
    // interruption, then take the (already buffered) slice.
    while let Err(e) = input.fill_buf() {
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
    input.fill_buf()
}
