//! Splitting a text into the sentences the engine reads one by one. Pure, no dependency.

/// A piece over this many bytes is cut.
pub const MAX_PIECE: usize = 300;
/// A piece under this many bytes joins the next.
pub const MIN_PIECE: usize = 20;

/// Words whose final dot does not end a sentence (lowercased).
const ABBREVIATIONS: &[&str] = &["m", "mm", "mme", "mlle", "dr", "pr", "st", "etc", "p", "pp", "cf", "ex", "vs", "e.g", "i.e"];

/// The sentences of `text`, none empty, none over `MAX_PIECE` bytes.
pub fn sentences(text: &str) -> Vec<String> {
    let mut joined: Vec<String> = Vec::new();
    let mut pending: Option<String> = None;
    for piece in raw_pieces(text) {
        let cur = match pending.take() {
            Some(short) => format!("{short} {piece}"),
            None => piece,
        };
        if cur.len() >= MIN_PIECE {
            joined.push(cur);
        } else {
            pending = Some(cur);
        }
    }
    joined.extend(pending);
    joined.into_iter().flat_map(|p| if p.len() > MAX_PIECE { cut(&p, MAX_PIECE) } else { vec![p] }).collect()
}

/// `piece` cut into parts of at most `max` bytes: after the last comma within the limit, else at the
/// last space, else at the last char boundary. A part is never empty, so the loop always ends.
pub fn cut(piece: &str, max: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = piece.trim();
    while rest.len() > max {
        let mut end = max;
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let window = &rest[..end];
        let at = match (window.rfind(','), window.rfind(' ')) {
            (Some(c), _) => c + 1,
            (None, Some(s)) if s > 0 => s,
            _ if end > 0 => end,
            _ => rest.chars().next().map_or(rest.len(), char::len_utf8),
        };
        parts.push(rest[..at].trim().to_string());
        rest = rest[at..].trim_start();
    }
    if !rest.is_empty() {
        parts.push(rest.to_string());
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// The lines as the writer meant them: a line the window or the page wrapped inside a sentence is
/// joined to the next (see `wraps`), so its words are not read apart. A hyphen that cut a word goes
/// when the word goes on in lowercase (`im-` `portance`), stays before a capital (`Jean-` `Pierre`).
fn unwrapped(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim) {
        match lines.last_mut() {
            Some(last) if wraps(last, line) => {
                if !last.ends_with('-') {
                    last.push(' ');
                } else if line.starts_with(char::is_lowercase) {
                    last.pop();
                }
                last.push_str(line);
            }
            _ => lines.push(line.to_string()),
        }
    }
    lines
}

/// Whether `next` goes on the sentence `last` was cut in: a word cut by a hyphen, a line that ends
/// on a comma, or a next line in lowercase. A blank line, a list item (`- `, `1.`) or a line in
/// capitals after a full line stays a line of its own: a title, an item, a new paragraph.
fn wraps(last: &str, next: &str) -> bool {
    let (Some(first), false) = (next.chars().next(), last.is_empty()) else { return false };
    let hyphen = last.ends_with('-') && last.chars().rev().nth(1).is_some_and(char::is_alphabetic);
    first.is_alphabetic() && (hyphen || last.ends_with(',') || first.is_lowercase())
}

/// The pieces between breaks, whitespace collapsed, empty ones gone. A line break left by
/// `unwrapped` is a break (a line without a final mark is a title or a list item; one with it ends
/// there anyway).
fn raw_pieces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |s: &str| {
        let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if !one.is_empty() {
            out.push(one);
        }
    };
    for line in &unwrapped(text) {
        let mut start = 0;
        let mut chars = line.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let ends = matches!(c, '.' | '?' | '!' | '…' | ';') && chars.peek().is_none_or(|(_, n)| n.is_whitespace());
            // A number like 3.14 has no whitespace after its dot, so it never gets here.
            if ends && !(c == '.' && abbreviation(&line[start..i])) {
                let end = i + c.len_utf8();
                push(&line[start..end]);
                start = end;
            }
        }
        push(&line[start..]);
    }
    out
}

/// Whether the word that ends `before` (the text up to a dot) is an abbreviation or an initial.
fn abbreviation(before: &str) -> bool {
    let word: Vec<char> = before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '.').collect();
    let word: String = word.into_iter().rev().collect();
    let mut chars = word.chars();
    let initial = matches!((chars.next(), chars.next()), (Some(c), None) if c.is_uppercase());
    initial || ABBREVIATIONS.contains(&word.to_lowercase().as_str())
}

#[cfg(test)]
mod tests;
