//! A hand scanner for `recently-used.xbel`: bytes in, local bookmarks out. Pure: no I/O, no log, no
//! slice by range (every cut is `get`, `find` or `split_once`), so a damaged file gives fewer
//! entries, never a panic.
//!
//! An entry's path is kept only if it is valid UTF-8 after percent-decoding: the executor takes
//! `&str`, so a file is never opened under a lossily converted name. A raw invalid byte in the file
//! becomes U+FFFD in the lossy read, and such an entry is dropped for the same reason.

use std::borrow::Cow;

/// The xbel is read only if it is at most this big.
pub const MAX_XBEL: u64 = 4 * 1024 * 1024;
pub const MAX_PATH: usize = 4096;
/// A path may be written with three bytes per byte (`%XX`).
pub const MAX_HREF: usize = 3 * MAX_PATH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub href: String,
    pub path: String,
    /// The later of `modified` and `visited`; a missing or wrong date counts as 0.
    pub recency: i64,
    pub folder: bool,
    pub mime: Option<String>,
}

/// The local bookmarks of `bytes`, newest first, a path once (its newest entry), at most `limit`.
pub fn parse(bytes: &[u8], limit: usize) -> Vec<Bookmark> {
    if limit == 0 {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(bytes);
    let mut out = Vec::new();
    let mut rest: &str = &text;
    while let Some(start) = next_bookmark(rest) {
        let Some(after) = rest.get(start + OPEN.len()..) else { break };
        let (attrs, tail) = attributes(after);
        let (_, inner) = tail.split_once('>').unwrap_or((tail, ""));
        // The element's own end: its closing tag, or the next element (a truncated or empty one).
        // The closing tag is looked for up to the next element only, so no search runs to the end
        // of the file once per tag.
        let next = next_bookmark(inner).unwrap_or(inner.len());
        let region = inner.get(..next).unwrap_or("");
        let body = region.get(..region.find("</bookmark>").unwrap_or(region.len())).unwrap_or("");
        if let Some(b) = bookmark(&attrs, body) {
            out.push(b);
            // Only the newest `limit` can survive: prune when twice as many are held.
            if out.len() >= limit.saturating_mul(2) {
                newest(&mut out, limit);
            }
        }
        rest = inner;
    }
    newest(&mut out, limit);
    out
}

/// Newest first (stable: equal dates keep the file's order), a path once, at most `limit`.
fn newest(out: &mut Vec<Bookmark>, limit: usize) {
    out.sort_by_key(|b| std::cmp::Reverse(b.recency));
    let mut seen = std::collections::HashSet::new();
    out.retain(|b| seen.insert(b.path.clone()));
    out.truncate(limit);
}

const OPEN: &str = "<bookmark";

/// The offset of the next `<bookmark` tag: not `<bookmark:applications>` and the like.
fn next_bookmark(s: &str) -> Option<usize> {
    let mut from = 0;
    loop {
        let p = from + s.get(from..)?.find(OPEN)?;
        let next = s.get(p + OPEN.len()..).and_then(|r| r.chars().next());
        if next.is_some_and(|c| c.is_whitespace() || c == '>' || c == '/') {
            return Some(p);
        }
        from = p + OPEN.len();
    }
}

type Attr<'a> = (&'a str, Cow<'a, str>);

/// The attributes at the start of `s`, in any order, quoted with `"` or `'`, and what follows the last
/// one read (from where the tag's `>` is searched).
fn attributes(s: &str) -> (Vec<Attr<'_>>, &str) {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some((name, raw, after)) = attribute(rest) {
        if let Some(v) = unescape(raw) {
            out.push((name, v));
        }
        rest = after;
    }
    (out, rest)
}

/// One `name="value"` at the start of `s`: the name, the raw value, what follows.
fn attribute(s: &str) -> Option<(&str, &str, &str)> {
    // Each search stops at the tag's end (`>`) or the next tag (`<`): none runs on to the end of the
    // file, so reading a hostile file costs time proportional to its size.
    let s = s.trim_start();
    let eq = s.find(['=', '>', '<'].as_slice()).filter(|&at| s.get(at..).is_some_and(|r| r.starts_with('=')))?;
    let (name, rest) = (s.get(..eq)?.trim(), s.get(eq + 1..)?);
    if name.is_empty() || name.contains(['/', '"', '\''].as_slice()) || name.contains(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let body = rest.get(1..)?;
    let end = body.find([quote, '<'].as_slice()).filter(|&at| body.get(at..).is_some_and(|r| r.starts_with(quote)))?;
    Some((name, body.get(..end)?, body.get(end + 1..)?))
}

fn attr<'a>(attrs: &'a [Attr<'_>], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_ref())
}

fn bookmark(attrs: &[Attr<'_>], body: &str) -> Option<Bookmark> {
    let href = attr(attrs, "href")?;
    if href.len() > MAX_HREF {
        return None;
    }
    let path = file_href_to_path(href)?;
    let date = |k| attr(attrs, k).and_then(iso8601).unwrap_or(0);
    let mime = body.find("<mime:mime-type").and_then(|p| {
        let (a, _) = attributes(body.get(p + "<mime:mime-type".len()..)?);
        attr(&a, "type").map(str::to_string)
    });
    Some(Bookmark {
        href: href.to_string(),
        path,
        recency: date("modified").max(date("visited")),
        folder: mime.as_deref() == Some("inode/directory"),
        mime,
    })
}

/// `YYYY-MM-DDTHH:MM:SS[.f]Z` to Unix seconds; a fraction is ignored; anything else is `None`.
pub fn iso8601(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let d = b.get(from..from + len)?;
        d.iter().all(u8::is_ascii_digit).then(|| d.iter().fold(0, |n, c| n * 10 + i64::from(c - b'0')))
    };
    let sep = |at: usize, c: u8| (b.get(at) == Some(&c)).then_some(());
    let (y, m, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (h, mi, sec) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    for (at, c) in [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')] {
        sep(at, c)?;
    }
    let tail = b.get(19..)?;
    let fraction = tail.strip_prefix(b".").and_then(|t| t.strip_suffix(b"Z"));
    if tail != b"Z" && !fraction.is_some_and(|f| !f.is_empty() && f.iter().all(u8::is_ascii_digit)) {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let month_days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=month_days).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400 + h * 3_600 + mi * 60 + sec)
}

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `file://` with an empty or `localhost` host, percent-decoded. `None` for another scheme or host,
/// a NUL, a result that is not UTF-8 or not absolute, or one over `MAX_PATH` bytes.
pub fn file_href_to_path(href: &str) -> Option<String> {
    let rest = href.strip_prefix("file://")?;
    let slash = rest.find('/')?;
    let (host, path) = (rest.get(..slash)?, rest.get(slash..)?);
    if !host.is_empty() && host != "localhost" {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&c) = bytes.get(i) {
        let hex = |k: usize| bytes.get(k).and_then(|h| char::from(*h).to_digit(16));
        match (c, hex(i + 1), hex(i + 2)) {
            (b'%', Some(hi), Some(lo)) => {
                out.push((hi * 16 + lo) as u8);
                i += 3;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    if out.len() > MAX_PATH || out.contains(&0) {
        return None;
    }
    let path = String::from_utf8(out).ok()?;
    (path.starts_with('/') && !path.contains('\u{FFFD}')).then_some(path)
}

/// `&amp; &lt; &gt; &quot; &apos; &#N; &#xN;`; an unknown entity or a code point that is no scalar
/// value gives `None`.
fn unescape(s: &str) -> Option<Cow<'_, str>> {
    if !s.contains('&') {
        return Some(Cow::Borrowed(s));
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((plain, tail)) = rest.split_once('&') {
        out.push_str(plain);
        let (name, after) = tail.split_once(';')?;
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let digits = name.strip_prefix('#')?;
                let code = match digits.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok()?,
                    None => digits.parse().ok()?,
                };
                out.push(char::from_u32(code)?);
            }
        }
        rest = after;
    }
    out.push_str(rest);
    Some(Cow::Owned(out))
}

#[cfg(test)]
mod tests;
