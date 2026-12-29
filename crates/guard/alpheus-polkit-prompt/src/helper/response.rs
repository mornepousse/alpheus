//! The answer written to the helper: one line, never longer than the helper reads.

use std::io::{self, Write};

/// Longest response the helper reads (`fgets(buf, 512)` keeps a byte for the NUL and one for `\n`).
pub const MAX_RESPONSE: usize = 510;

/// Writes a response: the bytes, then one `\n`. `InvalidInput` when it is over `MAX_RESPONSE` or
/// holds a `\n` (the helper would read two answers), and then nothing is written.
pub fn write_response(w: &mut impl Write, secret: &[u8]) -> io::Result<()> {
    if secret.len() > MAX_RESPONSE || secret.contains(&b'\n') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let mut line = Vec::with_capacity(secret.len() + 1);
    line.extend_from_slice(secret);
    line.push(b'\n');
    let sent = w.write_all(&line);
    alpheus_card::secret::wipe_bytes(&mut line);
    sent
}
