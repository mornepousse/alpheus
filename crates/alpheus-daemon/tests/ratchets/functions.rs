//! Where the functions of a source file are: the scanner the length and nesting ratchets share,
//! read from the blanked view of the code (a comment or a literal never moves a brace).

pub fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// One function with a body: where its name sits, and its closing brace.
pub struct Span {
    pub name_start: usize,
    pub name_end: usize,
    pub open: usize,
    pub close: usize,
}

/// The functions of a blanked text, in order of appearance. A function without a body and an
/// `fn(...)` pointer type are not functions; a nested function is a span of its own.
pub fn spans(view: &str) -> Vec<Span> {
    let b = view.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 < b.len() {
        let word = &b[i..i + 2] == b"fn" && (i == 0 || !is_ident(b[i - 1])) && b[i + 2].is_ascii_whitespace();
        if !word {
            i += 1;
            continue;
        }
        let name_start = i + 2 + b[i + 2..].iter().take_while(|c| c.is_ascii_whitespace()).count();
        let name_end = name_start + b[name_start..].iter().take_while(|c| is_ident(**c)).count();
        i = name_end.max(i + 2);
        if name_end == name_start {
            continue;
        }
        let Some(open) = body_open(b, name_end) else { continue };
        out.push(Span { name_start, name_end, open, close: close_of(b, open) });
    }
    out
}

/// The `{` that opens the body of the function whose name ends at `from`, if it has one.
fn body_open(b: &[u8], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (k, c) in b.iter().enumerate().skip(from) {
        match c {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => return None,
            b'{' if depth == 0 => return Some(k),
            _ => {}
        }
    }
    None
}

/// The `}` that closes the `{` at `open`.
pub fn close_of(b: &[u8], open: usize) -> usize {
    let mut braces = 0usize;
    for (k, c) in b.iter().enumerate().skip(open) {
        match c {
            b'{' => braces += 1,
            b'}' => {
                braces -= 1;
                if braces == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    open
}
