//! Tests of `[wallpaper]`'s check: the folder, the colour and the `then` command.

use crate::wallpaper::{WallpaperConfig, validate};
use alpheus_common::exec::argv::Argv;

fn with_then(words: &[&'static str]) -> WallpaperConfig {
    WallpaperConfig { then: Some(Argv::fixed(words)), ..WallpaperConfig::default() }
}

#[test]
fn a_bad_colour_is_refused() {
    let w = WallpaperConfig { color: "red".into(), ..WallpaperConfig::default() };
    assert_eq!(validate(&w), Err("wallpaper.color must be \"#rrggbb\"".into()));
}

#[test]
fn then_takes_the_file_once_as_a_whole_argument_and_never_as_the_program() {
    assert_eq!(validate(&with_then(&["example-theme", "{file}"])), Ok(()));
    let program = "wallpaper.then: the program must not contain \"{file}\"";
    assert_eq!(validate(&with_then(&["{file}"])), Err(program.into()));
    let once = "wallpaper.then must hold \"{file}\" at most once, as a whole argument";
    for bad in [&["example-theme", "{file}", "{file}"][..], &["example-theme", "--image={file}"]] {
        assert_eq!(validate(&with_then(bad)), Err(once.into()));
    }
}
