//! The `:` picker's keys of launcher.toml: `type` and `skin_tone`.

use serde::Deserialize;

/// The skin tone the picker applies to a tone-capable symbol at copy or type time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(try_from = "String")]
pub enum SkinTone {
    #[default]
    None,
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

impl SkinTone {
    /// The Emoji_Modifier (U+1F3FB..=U+1F3FF) of the tone; `None` for no tone.
    pub fn modifier(self) -> Option<char> {
        match self {
            SkinTone::None => None,
            SkinTone::Light => Some('\u{1F3FB}'),
            SkinTone::MediumLight => Some('\u{1F3FC}'),
            SkinTone::Medium => Some('\u{1F3FD}'),
            SkinTone::MediumDark => Some('\u{1F3FE}'),
            SkinTone::Dark => Some('\u{1F3FF}'),
        }
    }
}

impl TryFrom<String> for SkinTone {
    type Error = String;

    fn try_from(word: String) -> Result<Self, String> {
        Ok(match word.as_str() {
            "none" => SkinTone::None,
            "light" => SkinTone::Light,
            "medium-light" => SkinTone::MediumLight,
            "medium" => SkinTone::Medium,
            "medium-dark" => SkinTone::MediumDark,
            "dark" => SkinTone::Dark,
            _ => return Err("skin_tone: unknown tone (expected: none, light, medium-light, medium, medium-dark or dark)".into()),
        })
    }
}

/// `type` is an argv like `copy`: a blank program is refused, `[]` types nothing.
pub(super) fn check_type(argv: &[String]) -> Result<(), String> {
    if argv.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("type: empty program (expected: [\"program\", \"argument\", …], or [] to type nothing)".into());
    }
    Ok(())
}
