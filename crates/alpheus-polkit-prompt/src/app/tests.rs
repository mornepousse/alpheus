//! Tests of the prompt's pure parts: the bounded read, the font table, the keys.

use std::io::{self, Read};

use alpheus_common::polkit_request::{HelperPaths, Identity, encode};

use super::*;
use alpheus_card::style::font_config;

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

#[test]
fn key_of_maps_enter_escape_tab_backspace_and_text() {
    assert!(matches!(key_of(Keysym::Return, Some("\r")), Some(Key::Enter)));
    assert!(matches!(key_of(Keysym::KP_Enter, None), Some(Key::Enter)));
    assert!(matches!(key_of(Keysym::Escape, Some("\u{1b}")), Some(Key::Escape)));
    assert!(matches!(key_of(Keysym::Tab, Some("\t")), Some(Key::Tab)));
    assert!(matches!(key_of(Keysym::ISO_Left_Tab, None), Some(Key::Tab)));
    assert!(matches!(key_of(Keysym::BackSpace, Some("\u{8}")), Some(Key::Backspace)));
    assert!(matches!(key_of(Keysym::a, Some("é")), Some(Key::Text('é'))), "the first char of what was typed");
    assert!(key_of(Keysym::Shift_L, None).is_none(), "a modifier types nothing");
    assert!(key_of(Keysym::a, Some("")).is_none());
}
