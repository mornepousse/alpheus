//! `[displays]`, `[hooks]`, `[timer]`, `[clipboard]` and `[keyboard]`.

use super::*;

/// The durations the Tools menu offers for a scheduled power off: the label, then the length in
/// minutes.
pub const SHUTDOWN_DURATIONS: [(&str, u64); 5] = [("30 min", 30), ("1 h", 60), ("1 h 30", 90), ("2 h", 120), ("3 h", 180)];

/// What the cancel choice starts with: the label may carry the time left after it.
pub const SHUTDOWN_CANCEL: &str = "Cancel shutdown";

/// `[displays]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplaysConfig {
    /// Apply the profile whose screens are exactly the connected ones when they change.
    pub auto: bool,
    /// Where the DRM connectors are listed: a screen whose card is driven by `evdi` is DisplayLink.
    pub drm_dir: PathBuf,
}

impl Default for DisplaysConfig {
    fn default() -> Self {
        DisplaysConfig { auto: true, drm_dir: PathBuf::from("/sys/class/drm") }
    }
}

/// `[hooks]`: one argv per event, empty for none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HooksConfig {
    pub started: Vec<String>,
    pub theme_mode: Vec<String>,
    pub dnd: Vec<String>,
    pub battery_charge: Vec<String>,
    pub battery_level: Vec<String>,
    pub power_profile: Vec<String>,
    pub network: Vec<String>,
    pub vpn: Vec<String>,
    pub bluetooth: Vec<String>,
    pub privacy: Vec<String>,
    pub displays: Vec<String>,
    pub shield: Vec<String>,
    pub failed_units: Vec<String>,
}

impl HooksConfig {
    /// Every hook with its TOML key, in field order.
    pub fn commands(&self) -> [(&'static str, &[String]); 13] {
        [
            ("started", &self.started),
            ("theme_mode", &self.theme_mode),
            ("dnd", &self.dnd),
            ("battery_charge", &self.battery_charge),
            ("battery_level", &self.battery_level),
            ("power_profile", &self.power_profile),
            ("network", &self.network),
            ("vpn", &self.vpn),
            ("bluetooth", &self.bluetooth),
            ("privacy", &self.privacy),
            ("displays", &self.displays),
            ("shield", &self.shield),
            ("failed_units", &self.failed_units),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.commands().iter().all(|(_, c)| c.is_empty())
    }
}

/// `[hooks]` checked: a non-empty command has a non-blank program and no NUL in an argument.
pub(super) fn check_hooks(h: &HooksConfig) -> Result<(), String> {
    for (key, command) in h.commands() {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("hooks.{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("hooks.{key}: an argument holds a NUL"));
        }
    }
    Ok(())
}

/// The longest `[timer]` length, in minutes.
pub const TIMER_MINUTES_MAX: u32 = 180;
/// The most `[timer] rounds`.
pub const TIMER_ROUNDS_MAX: u8 = 12;

/// The chip when nothing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TimerIdle {
    /// One dim glyph, so the mouse can reach the popup.
    #[default]
    Glyph,
    /// Nothing drawn.
    Hidden,
}

/// `[clipboard]`: off by default, read at start.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    pub enabled: bool,
}

/// `[keyboard]`: how the keyboard module draws the layout and the mode.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyboardConfig {
    /// `English (US)` → `us` (`segments::short_layout`); false: the full name.
    pub short: bool,
    /// The bind mode after the layout when it is not `default`.
    pub show_mode: bool,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        KeyboardConfig { short: true, show_mode: true }
    }
}

/// `[timer]`. Lengths are minutes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimerConfig {
    /// The popup's Timer row at start.
    pub countdown: u32,
    pub work: u32,
    pub short_break: u32,
    pub long_break: u32,
    /// Work sessions before the long break.
    pub rounds: u8,
    /// Run as given at each end, never through a shell; empty: no sound.
    pub sound: Vec<String>,
    pub idle: TimerIdle,
    /// Where the scheduled shutdown lists processes to tell a locked session (`timer/lockscreen/mod.rs`);
    /// only a test changes it.
    pub proc_dir: PathBuf,
}

impl Default for TimerConfig {
    fn default() -> Self {
        TimerConfig {
            countdown: 10,
            work: 25,
            short_break: 5,
            long_break: 15,
            rounds: 4,
            sound: Vec::new(),
            idle: TimerIdle::Glyph,
            proc_dir: PathBuf::from("/proc"),
        }
    }
}

/// `[timer]` checked: every length 1 to 180 minutes, `rounds` 1 to 12, a non-blank sound program
/// with no NUL (as `[quick]`'s commands).
pub(super) fn check_timer(t: &TimerConfig) -> Result<(), String> {
    for (key, v) in
        [("timer.countdown", t.countdown), ("timer.work", t.work), ("timer.short_break", t.short_break), ("timer.long_break", t.long_break)]
    {
        if !(1..=TIMER_MINUTES_MAX).contains(&v) {
            return Err(format!("{key} {v} out of range 1 to {TIMER_MINUTES_MAX} minutes"));
        }
    }
    if !(1..=TIMER_ROUNDS_MAX).contains(&t.rounds) {
        return Err(format!("timer.rounds {} out of range 1 to {TIMER_ROUNDS_MAX}", t.rounds));
    }
    if t.sound.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("timer.sound: the program is blank".into());
    }
    if t.sound.iter().any(|a| a.contains('\0')) {
        return Err("timer.sound: an argument holds a NUL".into());
    }
    if !t.proc_dir.is_absolute() {
        return Err("timer.proc_dir must be an absolute path".into());
    }
    Ok(())
}

/// A number of minutes as the timer's chip writes it: `25m`, `1h05`.
pub fn minutes_text(minutes: u64) -> String {
    // `{:02}` pads to two digits, so five minutes past the hour reads `05`.
    if minutes < 60 { format!("{minutes}m") } else { format!("{}h{:02}", minutes / 60, minutes % 60) }
}

/// The Tools menu's choices for the shutdown, in order: while one is pending (`pending_left`, in
/// milliseconds), a first choice that cancels it and says when it was due (`Cancel shutdown (in
/// 1h20)`), then the five durations.
pub fn shutdown_labels(pending_left: Option<u64>) -> Vec<String> {
    let mut out = Vec::with_capacity(SHUTDOWN_DURATIONS.len() + 1);
    if let Some(left) = pending_left {
        out.push(format!("{SHUTDOWN_CANCEL} (in {})", minutes_text(left.div_ceil(60_000))));
    }
    out.extend(SHUTDOWN_DURATIONS.iter().map(|(label, _)| (*label).to_string()));
    out
}
