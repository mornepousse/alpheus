//! The tests of `symbols/tone.rs`.

use crate::symbols::tone::with_tone;
use alpheus_config::launcher::skin_tone::SkinTone;
use std::borrow::Cow;

#[test]
fn a_single_base_gets_the_modifier() {
    assert_eq!(with_tone("👍", true, SkinTone::Medium), "👍🏽");
    assert_eq!(with_tone("🧑‍🌾", true, SkinTone::Light), "🧑🏻‍🌾", "a sequence: the modifier follows its base");
}

#[test]
fn fe0f_after_the_base_is_dropped() {
    assert_eq!(with_tone("☝\u{fe0f}", true, SkinTone::Dark), "☝🏿");
}

#[test]
fn neutral_rows_stay_neutral() {
    for (symbol, capable, tone) in [("🧑‍🤝‍🧑", false, SkinTone::Dark), ("😀", false, SkinTone::Light), ("👍", true, SkinTone::None)]
    {
        assert!(matches!(with_tone(symbol, capable, tone), Cow::Borrowed(s) if s == symbol), "{symbol}");
    }
}
