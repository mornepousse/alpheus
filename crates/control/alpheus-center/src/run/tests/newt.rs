//! Tests of the newt palette (`run/tools/newt.rs`).

use crate::run::tools::newt::{NEWT_PALETTE, newt_colors};
use std::ffi::OsString;

fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
}

#[test]
fn the_palette_is_added_when_the_user_set_none() {
    assert_eq!(newt_colors(env(&[])), Some(NEWT_PALETTE));
    assert_eq!(newt_colors(env(&[("TERM", "foot")])), Some(NEWT_PALETTE));
}

#[test]
fn a_user_newt_colors_wins_even_empty() {
    assert_eq!(newt_colors(env(&[("NEWT_COLORS", "root=red,black")])), None);
    assert_eq!(newt_colors(env(&[("NEWT_COLORS", "")])), None);
}

#[test]
fn a_user_newt_colors_file_wins() {
    assert_eq!(newt_colors(env(&[("NEWT_COLORS_FILE", "/x")])), None);
}

#[test]
fn every_palette_entry_is_well_formed_and_known_to_newt() {
    const NAMES: [&str; 23] = [
        "root",
        "border",
        "window",
        "shadow",
        "title",
        "button",
        "actbutton",
        "checkbox",
        "actcheckbox",
        "entry",
        "label",
        "listbox",
        "actlistbox",
        "textbox",
        "acttextbox",
        "helpline",
        "roottext",
        "emptyscale",
        "fullscale",
        "disentry",
        "compactbutton",
        "actsellistbox",
        "sellistbox",
    ];
    assert!(!NEWT_PALETTE.chars().any(|c| c.is_whitespace() || c == ':'));
    let entries: Vec<&str> = NEWT_PALETTE.split(';').collect();
    assert_eq!(entries.len(), NAMES.len());
    for e in entries {
        let (name, colors) = e.split_once('=').expect(e);
        assert!(NAMES.contains(&name), "{name}");
        let (fg, bg) = colors.split_once(',').expect(e);
        assert!(!bg.contains(','), "{e}");
        assert!(!(fg.is_empty() && bg.is_empty()), "{e}");
    }
}
