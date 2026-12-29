//! Tests of the theme list (`entry.rs`): the wallpaper first, then every preset with a human name.

use alpheus_common::theme::presets::PRESETS;

use super::super::entry::*;

#[test]
fn the_list_is_the_wallpaper_then_every_preset_with_a_human_name() {
    let e = entries();
    assert_eq!(e.len(), PRESETS.len() + 1);
    assert_eq!((e[0].key, e[0].label), (WALLPAPER, "Wallpaper (matugen)"));
    for (entry, p) in e[1..].iter().zip(PRESETS) {
        assert_eq!(entry.key, p.name);
        assert_ne!(entry.label, p.name, "{} has a display name", p.name);
        assert_eq!(entry.dark_only, p.light.is_none());
    }
    let labels: Vec<_> = e.iter().map(|x| x.label).collect();
    assert_eq!(&labels[1..4], ["Catppuccin", "Gruvbox", "Tokyo Night"]);
    let dark_only: Vec<_> = e.iter().filter(|x| x.dark_only).map(|x| x.label).collect();
    assert_eq!(dark_only, ["Nord", "Dracula", "Phosphor"]);
    assert_eq!(e[13].label, "High contrast");
}
