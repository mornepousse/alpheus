//! `CustomVerb` and `CustomHue`, the payload of `alpheus-launch --custom <id> …`.

/// Maximum length (in ASCII bytes) of a custom bar slot identifier.
pub const CUSTOM_ID_MAX: usize = 24;
/// Maximum TTL (in seconds) of a custom bar slot (24 hours).
pub const CUSTOM_TTL_MAX: u64 = 86_400;

/// Whether `id` is a valid custom slot identifier: 1 to `CUSTOM_ID_MAX` ASCII bytes in
/// `a-z`, `0-9`, `-`, `_`.
pub fn custom_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= CUSTOM_ID_MAX
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

/// Optional colour role for a custom bar slot, drawn from the active theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomHue {
    Blue,
    Cyan,
    Green,
    Yellow,
    Orange,
    Purple,
    Error,
    Muted,
}

impl CustomHue {
    pub const ALL: [CustomHue; 8] = [
        CustomHue::Blue,
        CustomHue::Cyan,
        CustomHue::Green,
        CustomHue::Yellow,
        CustomHue::Orange,
        CustomHue::Purple,
        CustomHue::Error,
        CustomHue::Muted,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            CustomHue::Blue => "blue",
            CustomHue::Cyan => "cyan",
            CustomHue::Green => "green",
            CustomHue::Yellow => "yellow",
            CustomHue::Orange => "orange",
            CustomHue::Purple => "purple",
            CustomHue::Error => "error",
            CustomHue::Muted => "muted",
        }
    }

    pub fn parse(word: &str) -> Option<CustomHue> {
        match word {
            "blue" => Some(CustomHue::Blue),
            "cyan" => Some(CustomHue::Cyan),
            "green" => Some(CustomHue::Green),
            "yellow" => Some(CustomHue::Yellow),
            "orange" => Some(CustomHue::Orange),
            "purple" => Some(CustomHue::Purple),
            "error" => Some(CustomHue::Error),
            "muted" => Some(CustomHue::Muted),
            _ => None,
        }
    }
}

/// Push update for a declared custom bar slot (`alpheus-launch --custom <id> …`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomVerb {
    Set {
        id: String,
        icon: Option<char>,
        text: String,
        hue: Option<CustomHue>,
        tooltip: String,
        /// Optional per-push expiry in seconds (`1..=CUSTOM_TTL_MAX`); `None` uses the slot's config `ttl`.
        ttl: Option<u64>,
    },
    Clear {
        id: String,
    },
}
