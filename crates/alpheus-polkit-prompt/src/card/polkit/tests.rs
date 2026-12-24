//! Tests of the prompt's pure parts: the bounded read and the font table (the keys are `alpheus_card::screen::keys`'s).

use std::io::{self, Read};

use alpheus_common::polkit_request::{identity::Identity, probe::HelperPaths, request::encode};

use super::app::{MAX_STDIN, read_request};
use super::*;
use alpheus_card::card::span::Span;
use alpheus_card::card::tone::Tone;
use alpheus_card::card::view::{COLUMNS, rows};
use alpheus_card::paint::style::font_config;

fn request() -> Request {
    Request {
        cookie: "cookie-1".into(),
        message: "Authentication is needed to do a thing".into(),
        identities: vec![Identity::User(1000), Identity::Group(10)],
        helper: HelperPaths { socket: Some("/run/polkit/agent-helper.socket".into()), setuid: None },
    }
}

/// Endless zeros that fail the test when read past `limit` bytes.
struct Endless {
    read: usize,
    limit: usize,
}

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.read += buf.len();
        assert!(self.read <= self.limit, "read past the bound");
        buf.fill(0);
        Ok(buf.len())
    }
}

#[test]
fn read_request_refuses_oversized_input() {
    let mut r = Endless { read: 0, limit: 4 * MAX_STDIN };
    assert!(read_request(&mut r).is_none());
    // Valid request bytes followed by padding past the bound: refused, not truncated into a pass.
    let mut bytes = encode(&request());
    bytes.resize(MAX_STDIN + 1, b' ');
    assert!(read_request(&mut bytes.as_slice()).is_none());
}

#[test]
fn read_request_decodes_what_encode_wrote() {
    let r = request();
    let got = read_request(&mut encode(&r).as_slice()).expect("decodes");
    assert!(got == r);
    assert!(read_request(&mut &b"garbage"[..]).is_none());
}

fn dir_with(bar: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("alpheus-prompt-font-{}-{}", std::process::id(), bar.len()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bar.toml"), bar).unwrap();
    dir
}

#[test]
#[expect(clippy::float_cmp, reason = "the size is the literal read, stored unchanged")]
fn font_config_reads_only_the_font_table() {
    let dir = dir_with("height = 30\n\n[clock]\nformat = \"%H\"\n\n[unknown]\nx = 1\n\n[font]\nsize = 18\n");
    let font = font_config(&dir);
    assert_eq!(font.size, 18.0);
    assert_eq!(font.family, alpheus_common::config::font::FontConfig::default().family, "unset keys keep their default");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn font_config_defaults_on_garbage() {
    let dir = dir_with("this is [ not toml");
    assert_eq!(font_config(&dir), alpheus_common::config::font::FontConfig::default());
    let _ = std::fs::remove_dir_all(dir);
    let missing = std::env::temp_dir().join("alpheus-prompt-no-such-dir");
    assert_eq!(font_config(&missing), alpheus_common::config::font::FontConfig::default());
}

fn span(text: &str, tone: Tone) -> Span {
    Span { text: text.into(), tone }
}

/// The polkit card's rows, built from the driver's own view, against the literal words.
#[test]
fn polkit_rows_are_unchanged() {
    let polkit = Polkit {
        handle: None,
        turn: None,
        request: Request { message: "Install software".into(), ..request() },
        users: vec!["alice".to_string(), "bob".to_string()],
        chosen: 1,
        conv: Conversation::default(),
        token: None,
        pam_error: false,
    };
    let mut field = Field::new();
    field.ask("Password: ".into(), Echo::Hidden);
    for c in "abc".chars() {
        field.key(Key::Text(c), 2);
    }
    field.notice(Notice::Error("Authentication failed".into()));
    let r = rows(&polkit.view(&field), COLUMNS);
    assert_eq!(
        r,
        [
            vec![span("\u{f023} Authentication required", Tone::Title)],
            vec![span("Install software", Tone::Text)],
            vec![span("alice", Tone::Dim), span(" ", Tone::Dim), span("[bob]", Tone::Selected)],
            vec![span("Authentication failed", Tone::Error)],
            vec![span("Password: ", Tone::Dim), span("•••", Tone::Text), span("▏", Tone::Text)],
            vec![span("⏎ Authenticate  Esc Cancel  Tab User", Tone::Dim)],
        ]
    );
}
