//! Tests of the card's tones.

use alpheus_common::theme::settings::resolved::resolve_dir;

use super::super::style::*;
use crate::card::tone::Tone;
use std::path::Path;

#[test]
fn each_tone_takes_its_role_and_only_the_title_is_bold() {
    let roles = resolve_dir(Path::new("/nonexistent-alpheus-theme"), &alpheus_common::theme::saved::ThemeSaved::default(), || None).1.roles;
    assert_eq!(tone_style(Tone::Title, &roles), (roles.fg, true));
    assert_eq!(tone_style(Tone::Text, &roles), (roles.fg, false));
    assert_eq!(tone_style(Tone::Dim, &roles), (roles.fg_dim, false));
    assert_eq!(tone_style(Tone::Error, &roles), (roles.error, false));
    assert_eq!(tone_style(Tone::Selected, &roles), (roles.accent, false));
}
