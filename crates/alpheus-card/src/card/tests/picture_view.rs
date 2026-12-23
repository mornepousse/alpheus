//! Tests of a picture card's rows.

use unicode_width::UnicodeWidthStr;

use super::support::text;
use crate::card::body::Body;
use crate::card::picture::Picture;
use crate::card::picture::picture_view::{PictureView, picture_after};
use crate::card::span::Span;
use crate::card::view::{COLUMNS, View, rows};

fn picture_view<'a>(picture: Option<&'a Picture>, pairs: &'a [(&'static str, String)], message: &'a str) -> View<'a> {
    View {
        title: "Wi-Fi QR code",
        message,
        users: &[],
        chosen: 0,
        notice: None,
        body: Body::Picture(PictureView { picture, pairs }),
        keys: "Esc close",
    }
}

fn texts(rows: &[Vec<Span>]) -> Vec<String> {
    rows.iter().map(|r| text(r)).collect()
}

#[test]
fn picture_rows_order() {
    let pic = Picture::new(1, [true].into_iter()).unwrap();
    let pairs = [("Network", "Maison-Test".to_string()), ("Password", "fake-pass-1234".to_string())];
    let view = picture_view(Some(&pic), &pairs, "");
    assert_eq!(texts(&rows(&view, COLUMNS)), ["Wi-Fi QR code", "Network   Maison-Test", "Password  fake-pass-1234", "Esc close"]);
    assert_eq!(picture_after(&view), Some(0));
    assert_eq!(picture_after(&picture_view(None, &pairs, "Could not read the password")), None);
    let refusal = picture_view(None, &[], "Not connected to a Wi-Fi network");
    assert_eq!(texts(&rows(&refusal, COLUMNS)), ["Wi-Fi QR code", "Not connected to a Wi-Fi network", "Esc close"]);
    let open = picture_view(Some(&pic), &pairs[..1], "Open network, no password");
    assert_eq!(texts(&rows(&open, COLUMNS)), ["Wi-Fi QR code", "Network  Maison-Test", "Open network, no password", "Esc close"]);
}

#[test]
fn a_wide_password_wraps_by_width_never_cut() {
    let pic = Picture::new(1, [true].into_iter()).unwrap();
    let value: String = "漢字パスワード😀".chars().cycle().take(40).collect();
    let pairs = [("Network", "Maison-Test".to_string()), ("Password", value.clone())];
    let out = rows(&picture_view(Some(&pic), &pairs, ""), COLUMNS);
    let inner = usize::from(COLUMNS) - 2;
    let lines = texts(&out);
    let at = lines.iter().position(|l| l.starts_with("Password  ")).expect("the password row");
    let mut joined = String::new();
    for (i, line) in lines[at..lines.len() - 1].iter().enumerate() {
        assert!(line.width() <= inner, "{line:?} fits");
        assert!(!line.contains('…'), "never cut");
        let (pad, rest) = line.split_at(10);
        assert!(if i == 0 { pad == "Password  " } else { pad.trim().is_empty() }, "continuations are indented: {pad:?}");
        joined.push_str(rest);
    }
    assert_eq!(joined, value, "every character, in order");
    assert!(lines.len() - at > 2, "it took several rows");
}
