//! `[notifications]`, its rules and `[osd]`.

use super::*;

/// The bounds of `[notifications]`.
pub const NOTIFY_TIMEOUT_LIMIT: u32 = 600;
pub const NOTIFY_VISIBLE_MAX: u8 = 8;
pub const NOTIFY_WIDTH_MIN: u16 = 24;
pub const NOTIFY_WIDTH_MAX: u16 = 80;
pub const NOTIFY_HISTORY_MAX: u16 = 200;

/// `[notifications]`: the bubbles' timeouts, count and width, and the
/// history's length.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    /// Seconds a bubble stays when the app sends -1.
    pub timeout: u32,
    /// An app's own timeout is clamped to `timeout_min..=timeout_max` seconds; 0 means `timeout_max`.
    pub timeout_min: u32,
    pub timeout_max: u32,
    /// Bubbles shown at once (1 to 8); the others wait.
    pub max_visible: u8,
    /// A bubble's width in cells (24 to 80).
    pub width: u16,
    /// Entries the panel keeps (0 to 200; 0: none).
    pub history: u16,
    /// Do not disturb while the privacy graph shows a screen capture (needs `privacy` in `modules`).
    pub dnd_while_sharing: bool,
    /// `[[notifications.rules]]`: per app, first match wins, at most `NOTIFY_RULES_MAX`.
    pub rules: Vec<NotifyRule>,
}

/// At most this many `[[notifications.rules]]`.
pub const NOTIFY_RULES_MAX: usize = 32;
/// An app name longer than this never matches (the codec caps and cleans names).
pub const NOTIFY_RULE_APP_MAX: usize = 64;

/// What a rule does with a matching notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    /// No bubble; kept in the history and counted unread.
    Mute,
    /// Answered to the sender, never stored.
    Drop,
}

/// The urgency a rule gives a matching notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleUrgency {
    Low,
    Normal,
    Critical,
}

/// One `[[notifications.rules]]` entry: the app's whole name (any case) and what to do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotifyRule {
    pub app: String,
    #[serde(default)]
    pub action: Option<RuleAction>,
    #[serde(default)]
    pub urgency: Option<RuleUrgency>,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        NotificationsConfig {
            timeout: 5,
            timeout_min: 2,
            timeout_max: 20,
            max_visible: 4,
            width: 40,
            history: 50,
            dnd_while_sharing: false,
            rules: Vec::new(),
        }
    }
}

/// The bounds of `[osd]`.
pub const OSD_TIMEOUT_MIN: u32 = 600;
pub const OSD_TIMEOUT_MAX: u32 = 5000;
pub const OSD_WIDTH_MIN: u16 = 24;
pub const OSD_WIDTH_MAX: u16 = 60;
pub const OSD_MARGIN_MAX: u32 = 400;

/// What a pill can show (`[osd] kinds`). The three levels are on by default; the passive kinds are
/// opt-in. See docs/decisions.md, "An OSD kind is opt-in and brings the source it reads".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsdKind {
    /// The default sink's level, and its name card on a switch.
    Volume,
    /// The default source's mute flip.
    Mic,
    /// The backlight, on `alpheus-launch --osd brightness`.
    Brightness,
    /// The adapter powered on or off.
    Bluetooth,
    /// Do-not-disturb on or off, while alpheus serves notifications.
    Dnd,
    /// The active power profile.
    Profile,
    /// The keyboard layout.
    Layout,
    /// A new track while playing.
    Track,
}

impl OsdKind {
    /// The word `bar.toml` uses.
    pub fn name(self) -> &'static str {
        match self {
            OsdKind::Volume => "volume",
            OsdKind::Mic => "mic",
            OsdKind::Brightness => "brightness",
            OsdKind::Bluetooth => "bluetooth",
            OsdKind::Dnd => "dnd",
            OsdKind::Profile => "profile",
            OsdKind::Layout => "layout",
            OsdKind::Track => "track",
        }
    }

    /// The source the kind reads, started for it when `osd` is in `modules` (`modules::needs_of`).
    /// Brightness is read on request and do-not-disturb comes from the notifications module: none.
    pub(crate) fn needs(self) -> Needs {
        match self {
            OsdKind::Volume | OsdKind::Mic => Needs::SOUND.or(Needs::OSD_SCOPE),
            OsdKind::Bluetooth => Needs::BLUETOOTH,
            OsdKind::Profile => Needs::POWER_PROFILE,
            OsdKind::Track => Needs::MEDIA,
            OsdKind::Layout => Needs::KEYBOARD,
            OsdKind::Brightness | OsdKind::Dnd => Needs::NONE,
        }
    }
}

/// `[osd]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OsdConfig {
    /// Milliseconds the pill stays after the last change.
    pub timeout_ms: u32,
    /// Cells of the pill's row.
    pub width: u16,
    /// Logical px between the pill and the output's bottom edge.
    pub margin: u32,
    /// A device name in `backlight_dir`; empty: the first one in sorted order.
    pub backlight: String,
    /// Where the backlight devices are listed. Read only, and only on `alpheus-launch --osd brightness`.
    pub backlight_dir: PathBuf,
    /// Which pills show, each once.
    pub kinds: Vec<OsdKind>,
}

impl Default for OsdConfig {
    fn default() -> Self {
        OsdConfig {
            timeout_ms: 1300,
            width: 32,
            margin: 48,
            backlight: String::new(),
            backlight_dir: PathBuf::from("/sys/class/backlight"),
            kinds: vec![OsdKind::Volume, OsdKind::Mic, OsdKind::Brightness],
        }
    }
}

/// A device name as sysfs lists it: no path, nothing hidden, short.
pub(super) fn plain_device(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name != "."
        && name != ".."
        && !name.contains(['/', '\0'])
        && !name.chars().any(char::is_control)
}
