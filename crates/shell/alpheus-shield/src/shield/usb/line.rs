//! One line of USBGuard's listing, read token by token into a device.

use super::NAME_CHARS;
use alpheus_vocab::shield::usb_device::UsbDevice;

/// One token of the attribute text: a bare word or a quoted string (escapes decoded).
struct Token {
    quoted: bool,
    text: String,
}

/// A quote-aware tokenizer: bare words up to a space, `"…"` strings where only `\"` and `\\` are
/// decoded (any other backslash stays as text, never a control character).
fn tokens(s: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            chars.next();
            let mut text = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.peek() {
                        Some(&e @ ('"' | '\\')) => {
                            text.push(e);
                            chars.next();
                        }
                        _ => text.push('\\'),
                    },
                    c => text.push(c),
                }
            }
            out.push(Token { quoted: true, text });
        } else {
            let mut text = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                text.push(c);
                chars.next();
            }
            out.push(Token { quoted: false, text });
        }
    }
    out
}

/// Whether `text` is a vendor and product id: two groups of four lower-case hex digits around `:`.
fn is_vid_pid(text: &str) -> bool {
    let four_hex_digits = |group: &str| group.len() == 4 && group.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    match text.split_once(':') {
        Some((vendor, product)) => four_hex_digits(vendor) && four_hex_digits(product),
        None => false,
    }
}

/// Whether the token at `index` is the bare (unquoted) word `word`. A quoted string never counts,
/// so a device name cannot pose as the word block, id or name.
fn is_bare_word(tokens: &[Token], index: usize, word: &str) -> bool {
    match tokens.get(index) {
        Some(token) => !token.quoted && token.text == word,
        None => false,
    }
}

/// The value of the `name` attribute: the quoted token right after a bare `name` token, else "".
/// Text inside another attribute's quoted value is one token of its own, so it is never found here.
fn name_value(tokens: &[Token]) -> &str {
    for pair in tokens.windows(2) {
        if let [key, value] = pair
            && !key.quoted
            && key.text == "name"
            && value.quoted
        {
            return value.text.as_str();
        }
    }
    ""
}

/// One line of the listing as a device, or None when it is not a `<id>: block id <vid:pid> …` line.
pub(super) fn parse_line(line: &str) -> Option<UsbDevice> {
    let (id, rest) = line.trim_start().split_once(": ")?;
    // The id is 1 to 10 digits that fit a `u32`.
    if id.is_empty() || id.len() > 10 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let id: u32 = id.parse().ok()?;
    let tokens = tokens(rest);
    if !is_bare_word(&tokens, 0, "block") || !is_bare_word(&tokens, 1, "id") {
        return None;
    }
    let vid_pid = match tokens.get(2) {
        Some(token) if !token.quoted && is_vid_pid(&token.text) => token.text.clone(),
        _ => return None,
    };
    let name: String = alpheus_base::text::clean(name_value(&tokens)).trim().chars().take(NAME_CHARS).collect();
    let name = if name.trim().is_empty() { "?".to_string() } else { name };
    Some(UsbDevice { id, vid_pid, name })
}
