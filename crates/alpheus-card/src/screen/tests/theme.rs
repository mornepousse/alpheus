//! Tests of the card's colours: the saved theme wins.

use super::super::theme::roles_in;

#[test]
fn the_card_passes_the_saved_theme() {
    use alpheus_common::temp_path::TempPath;
    let config = TempPath::dir("card-theme-config");
    let state = TempPath::dir("card-theme-state");
    let none = TempPath::dir("card-theme-none");
    std::fs::write(state.join("settings.toml"), "[theme]\nmode = \"light\"\n").unwrap();
    std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let saved = roles_in(&config, &state, None);
    std::fs::write(config.join("theme.toml"), "mode = \"light\"\n").unwrap();
    let light = roles_in(&config, &none, None);
    std::fs::write(config.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let dark = roles_in(&config, &none, None);
    assert_ne!(light, dark);
    assert_eq!(saved, light, "the saved mode wins over theme.toml's");
}
