//! Review renders of the Super+X panel: `superx-<theme>-<view>.png` at scale 2, for Ink dark and
//! the default theme. `#[ignore]`d and inert unless `ALPHEUS_RENDER_DIR` names the folder to write
//! into. Not a test of the panel: its pixel tests are in `panel_tests.rs` and `frame_tests.rs`.

use super::frame_tests::painted;
use super::tests::{PINNED, panel_box, typed};
use alpheus_bar::paint::testing::write_png;
use alpheus_common::theme::Roles;
use alpheus_common::theme::presets::preset;
use alpheus_config::bar::bar_config::{DEFAULT_HEIGHT, FontConfig};
use alpheus_surface::keys::Key;
use std::path::PathBuf;

#[test]
#[ignore = "writes superx-<theme>-<view>.png when ALPHEUS_RENDER_DIR is set"]
fn render_the_tools_panel_for_review() {
    let Some(dir) = std::env::var_os("ALPHEUS_RENDER_DIR") else { return };
    let dir = PathBuf::from(dir);
    let (mut fonts, _) = alpheus_paint::fonts::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let themes = [("ink", preset("ink").expect("ink").dark), ("default", Roles::default())];
    for (theme, roles) in &themes {
        for view in ["home", "search", "category"] {
            let (mut l, b) = match view {
                "home" => panel_box(PINNED),
                _ => panel_box(""),
            };
            match view {
                "search" => typed(&mut l, "/sh"),
                "category" => drop(l.key(Key::Tab)),
                _ => {}
            }
            let (px, w, h, _) = painted(&mut fonts, &l, &b, 2, roles);
            let rgb: Vec<u8> = px.iter().flat_map(|c| [c.0, c.1, c.2]).collect();
            write_png(&dir.join(format!("superx-{theme}-{view}.png")), w, h, &rgb);
        }
    }
}
