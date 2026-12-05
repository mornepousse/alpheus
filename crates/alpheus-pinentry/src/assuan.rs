//! Assuan's line format, the protocol gpg-agent speaks to a pinentry: one command per line, its
//! argument percent-escaped, data lines escaped the same way.
//!
//! An argument (`SETDESC` and the other texts) is unescaped into a `String`: it is gpg-agent's text,
//! not a secret. An answer (the PIN) is escaped straight into a `Secret`, never into a growable type.
//!
//! Never:
//! - turn the PIN into a `String`: `escape_into` reads its bytes and writes the locked buffer;
//! - accept a line past `MAX_LINE`: libassuan refuses it, and so does this.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-pinentry".

use alpheus_card::secret::Secret;

/// Assuan's line limit, in bytes, without the line's end (libassuan's `ASSUAN_LINELENGTH` less CR LF).
pub const MAX_LINE: usize = 1000;

/// One line of gpg-agent's.
pub enum Line<'a> {
    Command { name: &'a str, arg: &'a str },
    TooLong,
}

/// The command and its (still escaped) argument, split at the first space.
pub fn parse(line: &str) -> Line<'_> {
    if line.len() > MAX_LINE {
        return Line::TooLong;
    }
    let (name, arg) = line.split_once(' ').unwrap_or((line, ""));
    Line::Command { name, arg }
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// `arg` with each `%XX` turned into its byte; a broken escape stays as it is, bytes that are not
/// UTF-8 become U+FFFD. For gpg-agent's texts only, never for a secret.
pub fn unescape(arg: &str) -> String {
    let b = arg.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let pair = (b[i] == b'%').then(|| Some((hex(*b.get(i + 1)?)?, hex(*b.get(i + 2)?)?))).flatten();
        match pair {
            Some((hi, lo)) => {
                out.push(hi << 4 | lo);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `%XX` for one byte, pushed into `out`.
fn push_escaped(byte: u8, out: &mut Secret) -> bool {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%') && out.push(char::from(HEX[usize::from(byte >> 4)])) && out.push(char::from(HEX[usize::from(byte & 15)]))
}

/// Appends `secret` to `out`, `%`, CR and LF percent-encoded (and any byte that is not UTF-8, which
/// the field never gives); false when it does not fit, `out` then holding part of it (the caller
/// drops it, which wipes it).
pub fn escape_into(secret: &[u8], out: &mut Secret) -> bool {
    for chunk in secret.utf8_chunks() {
        for c in chunk.valid().chars() {
            let done = match c {
                '%' | '\r' | '\n' => push_escaped(c as u8, out),
                c => out.push(c),
            };
            if !done {
                return false;
            }
        }
        for &byte in chunk.invalid() {
            if !push_escaped(byte, out) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests;
