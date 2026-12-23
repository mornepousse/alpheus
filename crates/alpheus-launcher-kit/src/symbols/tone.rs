//! The skin tone applied to a symbol at copy or type time: the stored symbol stays neutral.

use alpheus_config::launcher::skin_tone::SkinTone;
use std::borrow::Cow;

/// `symbol` with `tone`'s modifier after its first character, a U+FE0F that directly follows that
/// character dropped (the modifier replaces the emoji presentation selector). Borrowed, unchanged,
/// when the row takes no tone (`tone_capable` false) or the tone is `None`.
pub fn with_tone(symbol: &str, tone_capable: bool, tone: SkinTone) -> Cow<'_, str> {
    let (true, Some(modifier), Some(base)) = (tone_capable, tone.modifier(), symbol.chars().next()) else {
        return Cow::Borrowed(symbol);
    };
    let rest = &symbol[base.len_utf8()..];
    let rest = rest.strip_prefix('\u{fe0f}').unwrap_or(rest);
    let mut out = String::with_capacity(symbol.len() + modifier.len_utf8());
    out.push(base);
    out.push(modifier);
    out.push_str(rest);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
