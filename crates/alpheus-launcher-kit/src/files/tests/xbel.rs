use crate::files::xbel::{Bookmark, MAX_HREF, MAX_PATH, MAX_XBEL, file_href_to_path, iso8601, parse, unescape};
use std::fmt::Write as _;

const FIXTURE: &str = include_str!("fixture.xbel");

fn paths(b: &[Bookmark]) -> Vec<&str> {
    b.iter().map(|b| b.path.as_str()).collect()
}

#[test]
fn reads_the_local_entries_newest_first() {
    let b = parse(FIXTURE.as_bytes(), 100);
    let want: [(&str, &str, i64, bool, Option<&str>); 6] = [
        ("/home/user/Documents/report.pdf", "file:///home/user/Documents/report.pdf", 1797238800, false, Some("application/pdf")),
        ("/home/user/Projects", "file:///home/user/Projects", 1797156000, true, Some("inode/directory")),
        ("/home/user/a b.txt", "file://localhost/home/user/a%20b.txt", 1797060600, false, Some("text/plain")),
        ("/home/user/Tom & Jerry \u{263A}.txt", "file:///home/user/Tom%20&%20Jerry%20\u{263A}.txt", 1796990400, false, Some("text/plain")),
        ("/home/user/notes.txt", "file:///home/user/notes.txt", 1796976000, false, Some("text/plain")),
        ("/home/user/draft.txt", "file:///home/user/draft.txt", 1796774400, false, None),
    ];
    let got: Vec<_> = b.iter().map(|b| (b.path.as_str(), b.href.as_str(), b.recency, b.folder, b.mime.as_deref())).collect();
    assert_eq!(got, want);
}

#[test]
fn drops_remote_and_foreign_hrefs() {
    let b = parse(FIXTURE.as_bytes(), 100);
    for p in paths(&b) {
        assert!(p.starts_with("/home/user/"), "{p}");
        assert!(!p.contains("remote") && p != "/x", "{p}");
    }
    assert_eq!(b.len(), 6);
}

#[test]
fn a_non_utf8_path_is_dropped() {
    let x = "<bookmark href=\"file:///home/user/%FF.txt\" modified=\"2026-12-09T00:00:00Z\"></bookmark>";
    assert!(parse(x.as_bytes(), 10).is_empty());
    // Raw invalid bytes in the file are never turned into a replacement character.
    let mut raw = b"<bookmark href=\"file:///home/user/a".to_vec();
    raw.push(0xFF);
    raw.extend_from_slice(b".txt\" modified=\"2026-12-09T00:00:00Z\"></bookmark>");
    assert!(parse(&raw, 10).is_empty());
}

#[test]
fn bounds() {
    let b = parse(FIXTURE.as_bytes(), 2);
    assert_eq!(paths(&b), ["/home/user/Documents/report.pdf", "/home/user/Projects"]);
    assert!(parse(FIXTURE.as_bytes(), 0).is_empty());
    let long_path = format!("/{}", "a".repeat(MAX_PATH));
    assert_eq!(long_path.len(), MAX_PATH + 1);
    let long_href = format!("file:///{}", "a".repeat(MAX_HREF));
    assert_eq!(long_href.len(), MAX_HREF + 8);
    let ok = format!("/{}", "a".repeat(MAX_PATH - 1));
    let x = format!(
        "<bookmark href=\"file://{long_path}\"></bookmark><bookmark href=\"{long_href}\"></bookmark><bookmark href=\"file://{ok}\"></bookmark>"
    );
    let b = parse(x.as_bytes(), 10);
    assert_eq!(paths(&b), [ok.as_str()]);
}

#[test]
fn a_self_closing_element_does_not_borrow_the_next_ones_mime() {
    let x = "<bookmark href=\"file:///a\"/><bookmark href=\"file:///b\"><mime:mime-type type=\"text/plain\"/></bookmark>";
    let b = parse(x.as_bytes(), 10);
    let got: Vec<_> = b.iter().map(|b| (b.path.as_str(), b.mime.as_deref())).collect();
    assert_eq!(got, [("/a", None), ("/b", Some("text/plain"))]);
}

#[test]
fn iso8601_table() {
    for (s, want) in [
        ("1970-01-01T00:00:00Z", Some(0)),
        ("2026-12-15T10:20:30.123456Z", Some(1797330030)),
        ("2000-02-29T00:00:00Z", Some(951782400)),
        ("2026-13-01T00:00:00Z", None),
        ("2026-02-30T00:00:00Z", None),
        ("2026-12-15T24:00:00Z", None),
        ("2026-12-15T10:20:30", None),
        ("2026-12-15T10:20:30.Z", None),
        ("", None),
        ("2026-12-15", None),
    ] {
        assert_eq!(iso8601(s), want, "{s:?}");
    }
}

#[test]
fn href_to_path_table() {
    for (href, want) in [
        ("file:///a/b", Some("/a/b")),
        ("file://localhost/a%20b", Some("/a b")),
        ("file://otherhost/a", None),
        ("file://", None),
        ("file:a", None),
        ("sftp://h/a", None),
        ("file:///a%00b", None),
        ("file:///a%FF", None),
        ("file:///a%zz", Some("/a%zz")),
    ] {
        assert_eq!(file_href_to_path(href).as_deref(), want, "{href}");
    }
}

#[test]
fn entities() {
    assert_eq!(unescape("a&amp;b&lt;&gt;&quot;&apos;&#65;&#x263A;").as_deref(), Some("a&b<>\"'A\u{263A}"));
    assert_eq!(unescape("plain").as_deref(), Some("plain"));
    for bad in ["&nope;", "&#xD800;", "&#;", "&amp", "&#99999999999;"] {
        assert_eq!(unescape(bad), None, "{bad}");
    }
}

/// Every output of `parse` over a mutated fixture is a sane entry, and nothing panics.
#[test]
fn mutations_never_panic() {
    let base = FIXTURE.as_bytes();
    let mut x: u64 = 1;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..4_000 {
        let mut b = base.to_vec();
        let at = (next() % b.len() as u64) as usize;
        match next() % 3 {
            0 => b[at] ^= 1 << (next() % 8),
            1 => {
                b.remove(at);
            }
            _ => {
                let c = b[at];
                b.insert(at, c);
            }
        }
        for e in parse(&b, 1_000) {
            assert!(e.path.starts_with('/') && e.path.len() <= MAX_PATH, "{:?}", e.path);
            assert!(e.href.len() <= MAX_HREF);
        }
    }
}

/// Hostile input costs time proportional to its size: no search runs to the end of the file once
/// per tag.
#[test]
fn hostile_input_is_parsed_in_linear_time() {
    for unit in [
        "<bookmark>",
        "<bookmark x>",
        "<bookmark a=\">",
        "<bookmark/>",
        "<bookmark x=\"1\" y='2' z=",
        "<bookmark ",
        "<bookmark a=\"",
        "<bookmark href=\"file:///a\"",
        "<bookmark a=b ",
        "<bookmark a='\"",
        "<bookmark a=\"<",
    ] {
        let big = unit.repeat(MAX_XBEL as usize / unit.len());
        let start = std::time::Instant::now();
        let _ = parse(big.as_bytes(), 500);
        assert!(start.elapsed() < std::time::Duration::from_secs(2), "{unit:?}: {:?}", start.elapsed());
    }
}

/// Only the newest `limit` entries are kept while reading, and the result is the same as keeping all.
#[test]
fn pruning_while_reading_keeps_the_newest() {
    let mut x = String::new();
    for i in 0..2_000u32 {
        // Dates climb, then every path is seen twice (the older date of the second sighting loses).
        let (path, day) = (i % 1_000, 1 + i / 1_000);
        let _ = writeln!(x, "<bookmark href=\"file:///d/{path}\" modified=\"2026-12-{:02}T00:00:{:02}Z\"></bookmark>", day, i % 60);
    }
    let all = parse(x.as_bytes(), 2_000);
    assert_eq!(all.len(), 1_000, "a path once");
    let few = parse(x.as_bytes(), 3);
    assert_eq!(few, all.get(..3).unwrap_or(&[]));
}
