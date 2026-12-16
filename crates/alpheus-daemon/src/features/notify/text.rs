//! What a notification's text goes through before it is kept or drawn: byte caps, control and
//! invisible characters, the markup subset, the per-field cleaners, an action's label and key,
//! the glyph of a category and the name of an app.

use super::*;

/// (category prefix, glyph), first match wins.
const CATEGORIES: [(&str, char); 5] =
    [("email.", EMAIL), ("im.", CHAT), ("network.", NETWORK), ("device.", DEVICE), ("transfer.complete", DOWNLOAD)];
/// The five XML entities, decoded once.
const ENTITIES: [(&str, char); 5] = [("&amp;", '&'), ("&lt;", '<'), ("&gt;", '>'), ("&quot;", '"'), ("&apos;", '\'')];

/// `s` cut to at most `max` bytes, on a character boundary.
fn cut(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    // Step back from `max` to the start of the character that holds it, so no character is split.
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// `s` cut to at most `max` bytes, never inside a character.
pub fn cap_bytes(s: &str, max: usize) -> String {
    cut(s, max).to_string()
}

/// Trimmed, cut to `max` bytes, trimmed again (the cut may end on a space).
fn fit(s: &str, max: usize) -> String {
    cut(s.trim(), max).trim_end().to_string()
}

/// Controls and invisible/bidi formatting characters removed; `\r` dropped; `\t` a space; `\n`
/// and the Unicode line and paragraph separators a line break when `multiline`, a space otherwise.
fn clean(s: &str, multiline: bool) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\n' | '\u{2028}' | '\u{2029}' if multiline => Some('\n'),
            '\n' | '\u{2028}' | '\u{2029}' | '\t' => Some(' '),
            '\r' => None,
            c if c.is_control() || invisible(c) => None,
            c => Some(c),
        })
        .collect()
}

/// Where a tag that starts at `at` (on its `<`) ends.
enum TagEnd {
    /// Just past its `>`.
    At(usize),
    /// A `<` came first: the opening `<` was text.
    Broken,
    /// The input ended inside it.
    Unclosed,
}

/// Whether a whole tag (`<` to `>`) is a line break: its first token, cut at whitespace, `/` or
/// the `>`, is `br` in any case (`<br>`, `<br/>`, `<br / >`, `<br clear="all">`).
fn is_br(tag: &str) -> bool {
    let name = tag[1..].split(|c: char| c.is_whitespace() || matches!(c, '/' | '>')).next().unwrap_or_default();
    name.eq_ignore_ascii_case("br")
}

/// Where the tag that starts at the beginning of `at` ends. A quote opens a quoted part in which
/// `>` and `<` are plain characters, until the same quote closes it.
fn tag_end(at: &str) -> TagEnd {
    let mut quote = None;
    for (i, c) in at.char_indices().skip(1) {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return TagEnd::At(i + 1),
            (None, '<') => return TagEnd::Broken,
            (None, '"' | '\'') => quote = Some(c),
            // Inside a quote, or any other character: the tag goes on.
            _ => {}
        }
    }
    TagEnd::Unclosed
}

/// Markup to plain text, in one linear pass: a tag (`<` then an ASCII letter, `/`, `!`
/// or `?`, up to its `>` outside quotes) is removed, its content kept, a `<br>` becoming `\n`; any
/// other `<` is text, and so is a tag left unclosed, after which every `<` is text (no second
/// scan). The five XML entities are decoded once; anything else after `&` stays as sent.
pub fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    let mut tags_close = true;
    while let Some(i) = rest.find(['<', '&']) {
        out.push_str(&rest[..i]);
        let at = &rest[i..];
        if let Some(after) = at.strip_prefix('&') {
            match ENTITIES.iter().find(|(name, _)| at.starts_with(*name)) {
                Some((name, c)) => {
                    out.push(*c);
                    rest = &at[name.len()..];
                }
                None => {
                    out.push('&');
                    rest = after;
                }
            }
            continue;
        }
        let opens = at[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'));
        let end = if opens && tags_close { tag_end(at) } else { TagEnd::Broken };
        match end {
            TagEnd::At(n) => {
                if is_br(&at[..n]) {
                    out.push('\n');
                }
                rest = &at[n..];
            }
            other => {
                if matches!(other, TagEnd::Unclosed) {
                    tags_close = false;
                }
                out.push('<');
                rest = &at[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// An app name: one cleaned line, trimmed, at most MAX_APP bytes (never parsed as markup).
///
/// `cut(s, RAW_MAX)` comes first in every cleaner below: the rest of a hostile field is never
/// looked at.
pub fn app_text(s: &str) -> String {
    fit(&clean(cut(s, RAW_MAX), false), MAX_APP)
}

/// A summary: markup stripped, one cleaned line, trimmed, at most MAX_SUMMARY bytes.
pub fn summary_text(s: &str) -> String {
    fit(&clean(&strip_markup(cut(s, RAW_MAX)), false), MAX_SUMMARY)
}

/// A body: markup stripped, cleaned with its line breaks kept, trimmed, at most MAX_BODY bytes.
pub fn body_text(s: &str) -> String {
    fit(&clean(&strip_markup(cut(s, RAW_MAX)), true), MAX_BODY)
}

/// A string hint (desktop-entry, category, the synchronous tag): one cleaned line, trimmed, at most
/// MAX_HINT bytes; None when blank.
pub fn hint_text(s: &str) -> Option<String> {
    let t = fit(&clean(cut(s, RAW_MAX), false), MAX_HINT);
    if t.is_empty() { None } else { Some(t) }
}

/// An action: its key as sent (1 to MAX_KEY bytes, no control character: it goes back over D-Bus
/// unchanged, so it is refused rather than cut), its label one cleaned line of at most MAX_LABEL bytes.
pub fn action(key: &str, label: &str) -> Option<Action> {
    let sane = !key.is_empty() && key.len() <= MAX_KEY && !key.chars().any(char::is_control);
    if !sane {
        return None;
    }
    Some(Action { key: key.to_string(), label: fit(&clean(cut(label, RAW_MAX), false), MAX_LABEL) })
}

/// The first alphanumeric character of `s` that takes exactly one cell (never a lone combining
/// mark, never a wide one such as '微': the glyph has one cell), upper-cased.
fn first_letter(s: &str) -> Option<char> {
    for c in s.chars() {
        // `encode_utf8` needs a buffer to write the character into; `text_width` measures it in cells.
        if c.is_alphanumeric() && text_width(c.encode_utf8(&mut [0; 4])) == 1 {
            return c.to_uppercase().next();
        }
    }
    None
}

/// A notification's glyph: the bar's table by identity, then the category's glyph, then
/// the identity's first letter (a reverse-DNS identity's last label first), then GENERIC.
pub fn glyph_for(identity: &str, category: Option<&str>) -> char {
    if let Some(glyph) = icons::find(identity) {
        return glyph;
    }
    if let Some(category) = category {
        for (prefix, glyph) in CATEGORIES {
            if category.starts_with(prefix) {
                return glyph;
            }
        }
    }
    if let Some(letter) = first_letter(app_label(identity)) {
        return letter;
    }
    if let Some(letter) = first_letter(identity) {
        return letter;
    }
    icons::GENERIC
}

/// The name shown for `identity` when the app sent none (the portal's): a reverse-DNS desktop
/// entry's last label ("Fractal" for org.gnome.Fractal), else the identity as it is.
pub fn app_label(identity: &str) -> &str {
    match identity.rsplit('.').next() {
        Some(label) if !label.is_empty() && !identity.contains(char::is_whitespace) => label,
        _ => identity,
    }
}
