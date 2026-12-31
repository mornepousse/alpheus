//! `Pill`, what the on-screen display says, and its fixed words for the log.

use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_sources::power::profile::Profile;

/// What the pill says. One at a time: a newer one replaces it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pill {
    /// The default sink's level.
    Volume(Volume),
    /// The default sink switched: its name in place of the bar, and its level.
    Sink { label: String, volume: Volume },
    /// The default source's mute flipped (its level shown, never a reason to show).
    Mic(Volume),
    /// The backlight, 0 to 100 %.
    Brightness(u8),
    /// The Bluetooth adapter powered on (true) or off.
    Bluetooth(bool),
    /// Do-not-disturb turned on (true) or off.
    Dnd(bool),
    /// The active power profile changed to this one.
    Profile(Profile),
    /// The keyboard layout changed to this one: its full name, as the compositor gives it.
    Layout(String),
    /// A new track started playing: its title (the bar's media view, already capped).
    Track(String),
    /// A script-supplied level gauge (`--osd show --level`).
    CustomLevel { icon: Option<char>, percent: u8 },
    /// A script-supplied text or state pill (`--osd show --label`).
    CustomText { icon: Option<char>, label: String, word: String },
}

/// The pill in a log line: fixed words and numbers, never a device name, a profile, a layout or a
/// track title (a label stays out of the journal; a guardrail reads these arms).
pub fn describe(pill: &Pill) -> String {
    let muted = |v: &Volume| if v.muted { " muted" } else { "" };
    match pill {
        Pill::Volume(v) => format!("volume {}%{}", v.percent, muted(v)),
        Pill::Sink { volume, .. } => format!("default sink changed, {}%{}", volume.percent, muted(volume)),
        Pill::Mic(v) => format!("mic {}%{}", v.percent, muted(v)),
        Pill::Brightness(p) => format!("brightness {p}%"),
        Pill::Bluetooth(true) => "bluetooth on".into(),
        Pill::Bluetooth(false) => "bluetooth off".into(),
        Pill::Dnd(true) => "dnd on".into(),
        Pill::Dnd(false) => "dnd off".into(),
        Pill::Profile(_) => "profile changed".into(),
        Pill::Layout(_) => "layout changed".into(),
        Pill::Track(_) => "track changed".into(),
        Pill::CustomLevel { .. } => "custom level".into(),
        Pill::CustomText { .. } => "custom text".into(),
    }
}
