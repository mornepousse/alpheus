//! The exact strings of the redaction: replaced in any case, or as whole words.

/// Two characters equal up to Unicode case (single-character mappings: `É`/`é`).
fn eq_ci(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// `text` with each case-insensitive occurrence of `needle` replaced by `to`.
pub(super) fn replace_ci(text: &str, needle: &str, to: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let pin: Vec<char> = needle.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let end = i + pin.len();
        if !pin.is_empty() && end <= chars.len() && chars[i..end].iter().zip(&pin).all(|(a, b)| eq_ci(*a, *b)) {
            out.push_str(to);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// `text` with each case-insensitive whole-word occurrence of `needle` replaced by `to`: no
/// letter right before or after it (a digit, a dash, a dot or the end all count as the word's
/// edge, and so does a systemd `\xHH` escape before it).
pub(super) fn replace_word_ci(text: &str, needle: &str, to: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let pin: Vec<char> = needle.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let end = i + pin.len();
        let hit = end <= chars.len()
            && chars[i..end].iter().zip(&pin).all(|(a, b)| eq_ci(*a, *b))
            && !chars.get(end).is_some_and(|c| c.is_alphabetic())
            && (i == 0 || !chars[i - 1].is_alphabetic() || escaped_before(&chars, i));
        if hit {
            out.push_str(to);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// The four characters before `i` are a systemd `\xHH` escape.
pub(super) fn escaped_before(chars: &[char], i: usize) -> bool {
    i >= 4
        && chars[i - 4] == '\\'
        && chars[i - 3].eq_ignore_ascii_case(&'x')
        && chars[i - 2].is_ascii_hexdigit()
        && chars[i - 1].is_ascii_hexdigit()
}
