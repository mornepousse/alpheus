//! niri's KDL config lines read as binds, includes and groups.
//!
//! `binds { COMBO [props…] { action [args…]; } }` becomes binds, `include [optional=true] "path"`
//! queues the next file(s), `// ── Name ──` opens a group; mouse/wheel/touchpad binds, slashdash
//! nodes (`/- …`) and every other top-level block are skipped.

use crate::tools::binds::describe::{self, rule_name};
use crate::tools::binds::dialect::Dialect;
use crate::tools::binds::files::Files;
use crate::tools::binds::limits::MAX_LINE;
use crate::tools::binds::parse::Parse;
use crate::tools::binds::sway::include;
use std::path::{Path, PathBuf};

/// Where the parser currently sits inside one KDL file.
enum State {
    Top,
    /// Inside any top-level block other than `binds` (or a slashdashed `binds` block).
    Skip {
        depth: usize,
    },
    /// Inside a top-level `binds { … }` block.
    InBinds,
    /// Inside a slashdashed node inside `binds { … }`.
    SkipInBinds {
        depth: usize,
    },
    /// Collecting a multi-line bind body `{ … }` inside `binds`.
    InBindBody {
        header: String,
        above: Option<String>,
        body: String,
        depth: usize,
    },
}

/// Parses one KDL file's `text` (its folder is `here`) into `st`; gives its `include` paths.
pub(crate) fn parse(text: &str, here: &Path, st: &mut Parse, files: &dyn Files, taken: &[PathBuf]) -> Vec<PathBuf> {
    let mut includes = Vec::new();
    let mut state = State::Top;
    let mut comment_depth: usize = 0;

    for raw in text.lines() {
        let line = st.cut_line(raw);
        let (code, line_comment) = strip_comments(line, &mut comment_depth);
        let code = code.trim();

        if code.is_empty() {
            if let Some(comment) = line_comment {
                let comment = comment.trim_start_matches('/').trim();
                if matches!(state, State::Top | State::InBinds) {
                    match rule_name(comment) {
                        Some(Some(name)) => {
                            st.open_group(name.to_string());
                            st.above = None;
                        }
                        Some(None) => st.above = None,
                        None => st.above = Some(comment.to_string()).filter(|c| !c.is_empty()),
                    }
                }
            } else if matches!(state, State::Top | State::InBinds) {
                st.above = None;
            }
            continue;
        }

        match &mut state {
            State::Top => {
                st.above = None;
                if let Some(after) = code.strip_prefix("/-") {
                    let delta = brace_delta(after);
                    if delta > 0 {
                        state = State::Skip { depth: delta };
                    }
                    continue;
                }
                if is_include_line(code) {
                    if let Some(path) = extract_first_quoted(code) {
                        include(&path, here, files, st, &mut includes, taken);
                    } else {
                        st.out.not_understood += 1;
                    }
                    continue;
                }
                if is_binds_open(code) {
                    let delta = brace_delta(code);
                    if delta > 0 {
                        state = State::InBinds;
                    }
                    continue;
                }
                let delta = brace_delta(code);
                if delta > 0 {
                    state = State::Skip { depth: delta };
                }
            }
            State::Skip { depth } => {
                apply_braces(code, depth);
                if *depth == 0 {
                    state = State::Top;
                }
            }
            State::SkipInBinds { depth } => {
                apply_braces(code, depth);
                if *depth == 0 {
                    state = State::InBinds;
                }
            }
            State::InBindBody { header, above, body, depth } => {
                if let Some((before_close, _)) = split_closing_brace(code, depth) {
                    append_bounded(body, before_close);
                    let header = std::mem::take(header);
                    let above = above.take();
                    let body = std::mem::take(body);
                    emit_bind(&header, &body, line_comment.as_deref(), above, st);
                    state = State::InBinds;
                } else {
                    append_bounded(body, code);
                }
            }
            State::InBinds => {
                let above = st.above.take();
                if code.starts_with('}') {
                    state = State::Top;
                    continue;
                }
                if let Some(after) = code.strip_prefix("/-") {
                    let delta = brace_delta(after);
                    if delta > 0 {
                        state = State::SkipInBinds { depth: delta };
                    }
                    continue;
                }
                let Some((header, after_open)) = split_unquoted_char(code, '{') else {
                    st.out.not_understood += 1;
                    continue;
                };
                let mut depth = 1;
                if let Some((body, _)) = split_closing_brace(after_open, &mut depth) {
                    emit_bind(header.trim(), body.trim(), line_comment.as_deref(), above, st);
                } else {
                    let mut body = String::new();
                    append_bounded(&mut body, after_open);
                    state = State::InBindBody { header: header.trim().to_string(), above, body, depth };
                }
            }
        }
    }

    includes
}

/// Removes `/* … */` block comments (nested, tracked in `block_depth`) and any trailing `// …`
/// comment outside `"…"` strings. Returns the remaining code and the `//` comment text if any.
fn strip_comments(line: &str, block_depth: &mut usize) -> (String, Option<String>) {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < bytes.len() {
        if *block_depth > 0 {
            if bytes.get(i..i + 2) == Some(b"/*") {
                *block_depth = block_depth.saturating_add(1);
                i += 2;
            } else if bytes.get(i..i + 2) == Some(b"*/") {
                *block_depth = block_depth.saturating_sub(1);
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if in_string {
            let Some(ch) = line.get(i..).and_then(|s| s.chars().next()) else { break };
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += ch.len_utf8();
            continue;
        }
        if bytes.get(i..i + 2) == Some(b"//") {
            let comment = line.get(i + 2..).unwrap_or_default().trim();
            let comment = (!comment.is_empty()).then(|| comment.to_string());
            return (out, comment);
        }
        if bytes.get(i..i + 2) == Some(b"/*") {
            *block_depth = block_depth.saturating_add(1);
            i += 2;
            continue;
        }
        let Some(ch) = line.get(i..).and_then(|s| s.chars().next()) else { break };
        if ch == '"' {
            in_string = true;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, None)
}

/// Net `{` minus `}` count outside `"…"` strings (floored at 0).
fn brace_delta(code: &str) -> usize {
    let mut depth = 0usize;
    apply_braces(code, &mut depth);
    depth
}

fn apply_braces(code: &str, depth: &mut usize) {
    let mut in_string = false;
    let mut escaped = false;
    for ch in code.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => *depth = depth.saturating_add(1),
            '}' => *depth = depth.saturating_sub(1),
            _ => {}
        }
    }
}

/// Splits `code` at the first unquoted occurrence of `needle`.
fn split_unquoted_char(code: &str, needle: char) -> Option<(&str, &str)> {
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in code.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
        } else if ch == needle {
            return code.get(..idx).zip(code.get(idx + ch.len_utf8()..));
        }
    }
    None
}

/// Updates `depth` across `code`; if `depth` reaches 0 at a `}`, returns `(before, after)`.
fn split_closing_brace<'a>(code: &'a str, depth: &mut usize) -> Option<(&'a str, &'a str)> {
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in code.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => *depth = depth.saturating_add(1),
            '}' => {
                *depth = depth.saturating_sub(1);
                if *depth == 0 {
                    return code.get(..idx).zip(code.get(idx + 1..));
                }
            }
            _ => {}
        }
    }
    None
}

fn append_bounded(buf: &mut String, piece: &str) {
    let piece = piece.trim();
    if piece.is_empty() || buf.len() >= MAX_LINE {
        return;
    }
    if !buf.is_empty() {
        buf.push(' ');
    }
    let room = MAX_LINE.saturating_sub(buf.len());
    if piece.len() <= room {
        buf.push_str(piece);
        return;
    }
    let mut end = room;
    while !piece.is_char_boundary(end) {
        end -= 1;
    }
    buf.push_str(piece.get(..end).unwrap_or_default());
}

fn is_include_line(code: &str) -> bool {
    code.strip_prefix("include").is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

fn is_binds_open(code: &str) -> bool {
    let Some(rest) = code.strip_prefix("binds") else { return false };
    let rest = rest.trim_start();
    rest.starts_with('{') && (code.len() == 5 + rest.len() || code.as_bytes().get(5).is_some_and(u8::is_ascii_whitespace))
}

/// Extracts and unescapes the first `"…"` string in `text`.
fn extract_first_quoted(text: &str) -> Option<String> {
    let (_, rest) = text.split_once('"')?;
    let (value, _) = parse_quoted_body(rest)?;
    Some(value)
}

/// Parses the body of a `"…"` string starting just after the opening `"`, returning `(unescaped, rest)`.
fn parse_quoted_body(s: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => return s.get(idx + 1..).map(|rest| (out, rest)),
            '\\' => {
                let (_, esc) = chars.next()?;
                match esc {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    None
}

/// Extracts `hotkey-overlay-title="..."` from a bind header when set to a non-empty string.
fn overlay_title(header: &str) -> Option<String> {
    let (_, rest) = header.split_once("hotkey-overlay-title=")?;
    let rest = rest.trim_start();
    let after_quote = rest.strip_prefix('"')?;
    let (title, _) = parse_quoted_body(after_quote)?;
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_string())
}

/// Whether a niri combo is a mouse wheel, touchpad scroll or pointer button bind.
fn is_pointer_combo(combo: &str) -> bool {
    let lower = combo.to_ascii_lowercase();
    lower.contains("wheelscroll") || lower.contains("touchpadscroll") || lower.contains("mouse")
}

/// Tokenises one KDL action node (`spawn "alpheus-launch" "--toggle";`) into `(action, args)`.
fn parse_action(body: &str) -> Option<(String, String)> {
    let mut rest = body.trim().trim_end_matches(';').trim();
    if rest.is_empty() {
        return None;
    }
    let mut tokens = Vec::new();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('"') {
            let (val, tail) = parse_quoted_body(after)?;
            tokens.push(val);
            rest = tail.trim_start();
        } else {
            let end = rest.find(|c: char| c.is_whitespace() || c == ';').unwrap_or(rest.len());
            if end == 0 {
                break;
            }
            let Some((token, tail)) = rest.split_at_checked(end) else { break };
            tokens.push(token.to_string());
            rest = tail.trim_start();
            if rest.starts_with(';') {
                break;
            }
        }
    }
    let mut iter = tokens.into_iter();
    let action = iter.next()?;
    if action.is_empty() {
        return None;
    }
    let args = iter.collect::<Vec<_>>().join(" ");
    Some((action, args))
}

fn emit_bind(header: &str, body: &str, trailing: Option<&str>, above: Option<String>, st: &mut Parse) {
    let combo_raw = header.split_whitespace().next().unwrap_or_default();
    if combo_raw.is_empty() {
        st.out.not_understood += 1;
        return;
    }
    if is_pointer_combo(combo_raw) {
        return;
    }
    let Some((action, args)) = parse_action(body) else {
        st.out.not_understood += 1;
        return;
    };
    let (mods, key) = match combo_raw.rsplit_once('+') {
        Some((mods, key)) if !key.is_empty() => (mods, key),
        _ => ("", combo_raw),
    };
    let title = overlay_title(header);
    let description = match (title, trailing, above) {
        (Some(t), _, _) => t,
        (None, Some(t), _) => t.to_string(),
        (None, None, Some(a)) => a,
        (None, None, None) => describe::humanise(Dialect::Niri, &action, &args),
    };
    let command = if args.is_empty() { action } else { format!("{action} {args}") };
    st.push(describe::combo(Dialect::Niri, mods, key), description, command);
}
