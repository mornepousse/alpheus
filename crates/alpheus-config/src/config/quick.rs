//! `[quick]` and `[power]`, with their checks.

use super::*;
pub use alpheus_common::toggle_state::{StateForm, state_form};

/// The largest `[quick] step`, in percent.
pub const QUICK_STEP_MAX: u8 = 25;

/// One configured toggle of the panel: the command its row runs, and where its
/// state is read from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleConfig {
    /// Run as given, never through a shell; empty: the row is hidden.
    pub toggle: Vec<String>,
    /// "", `"file:<path>"` or `"process:<name>"` (`state_form`).
    pub state: String,
}

/// A configured toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    KeepAwake,
    NightLight,
}

impl Toggle {
    pub const ALL: [Toggle; 2] = [Toggle::KeepAwake, Toggle::NightLight];

    /// Its place in `Quick::toggles` and `Quick::reread_toggles`.
    pub fn index(self) -> usize {
        match self {
            Toggle::KeepAwake => 0,
            Toggle::NightLight => 1,
        }
    }

    pub fn config(self, c: &QuickConfig) -> &ToggleConfig {
        match self {
            Toggle::KeepAwake => &c.keep_awake,
            Toggle::NightLight => &c.night_light,
        }
    }

    /// In the log: "quick: keep awake".
    pub fn word(self) -> &'static str {
        match self {
            Toggle::KeepAwake => "keep awake",
            Toggle::NightLight => "night light",
        }
    }
}

/// `[quick]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuickConfig {
    /// The `quick` module's cell: one glyph that opens the whole panel (Nerd Font "tune" by default);
    /// empty draws no cell.
    pub glyph: String,
    /// Percent per ←/→ or wheel notch on a slider, 1 to 25.
    pub step: u8,
    pub keep_awake: ToggleConfig,
    pub night_light: ToggleConfig,
    /// The session buttons' commands, run as given; an empty one hides its button. Reboot and power
    /// off ask once more first. Nothing here handles sleep or screen-off.
    pub lock: Vec<String>,
    pub logout: Vec<String>,
    pub reboot: Vec<String>,
    pub poweroff: Vec<String>,
    /// The Wi-Fi detail's `More…`, run as given: enterprise Wi-Fi, hidden
    /// networks, VPN, hotspot. None: absent from bar.toml, the managed window on the network
    /// tool (`quick/more.rs`); an empty list hides the row.
    pub wifi_more: Option<Vec<String>>,
    /// The VPN detail's `More…`, run as given: editing a profile, a secret. None:
    /// absent from bar.toml, the managed window on the connection editor; an empty list hides the row.
    pub vpn_more: Option<Vec<String>>,
    /// The `Mixer…` row, run as given. None: absent from bar.toml, the managed window on the
    /// mixer; an empty list hides the row.
    pub mixer: Option<Vec<String>>,
    /// The do-not-disturb detail's "Until" entry, `HH:MM` (local time).
    pub dnd_until: String,
    /// The keyboard backlight row (still hidden without a `*::kbd_backlight` LED); false: nothing
    /// read at open.
    pub kbd_backlight: bool,
    /// Where LEDs are listed (absolute): the keyboard backlight is read there, never written.
    pub kbd_backlight_dir: PathBuf,
    /// The airplane mode row (still hidden without a Wi-Fi, Bluetooth or WWAN radio); false:
    /// nothing read at open.
    pub airplane: bool,
    /// Where rfkill switches are listed (absolute): the radios are read there, never written.
    pub rfkill_dir: PathBuf,
}

impl QuickConfig {
    /// `dnd_until` as `(hour, minute)`; 8:00 for a text `check_quick` would have refused.
    pub fn dnd_until_hm(&self) -> (u32, u32) {
        alpheus_common::local_time::parse_clock(&self.dnd_until).unwrap_or((8, 0))
    }

    /// Whether any session entry (lock, logout, reboot, power off) has a command: the power button
    /// and the panel's session buttons exist only then.
    pub fn any_session_command(&self) -> bool {
        [&self.lock, &self.logout, &self.reboot, &self.poweroff].iter().any(|c| !c.is_empty())
    }
}

impl Default for QuickConfig {
    /// Neutral defaults: the session's lock through logind (hypridle or swayidle run the
    /// lock command), reboot and power off through systemd, no logout and no toggle.
    fn default() -> Self {
        // The session commands are alpheus-common's: the control center's Power tab runs the same.
        let session = alpheus_common::backends::SessionCommands::default();
        QuickConfig {
            glyph: "\u{F062E}".into(),
            step: 5,
            keep_awake: ToggleConfig::default(),
            night_light: ToggleConfig::default(),
            lock: session.lock,
            logout: session.logout,
            reboot: session.reboot,
            poweroff: session.poweroff,
            wifi_more: None,
            vpn_more: None,
            mixer: None,
            dnd_until: format!("{:02}:{:02}", session.dnd_until.0, session.dnd_until.1),
            kbd_backlight: session.kbd_backlight,
            kbd_backlight_dir: session.kbd_backlight_dir,
            airplane: session.airplane,
            rfkill_dir: session.rfkill_dir,
        }
    }
}

/// `[quick]` checked: `step` in range; every non-empty command with a non-blank program and no NUL; a toggle's
/// `state` only with its `toggle`, and in one of the three forms.
pub(super) fn check_quick(q: &QuickConfig) -> Result<(), String> {
    if !(1..=QUICK_STEP_MAX).contains(&q.step) {
        return Err(format!("quick.step {} out of range 1 to {QUICK_STEP_MAX}", q.step));
    }
    if q.glyph.chars().count() > 1 || q.glyph.chars().any(char::is_control) {
        return Err("quick.glyph: at most one character, not a control character".into());
    }
    let no_more: &[String] = &[];
    for (key, command) in [
        ("quick.lock", q.lock.as_slice()),
        ("quick.logout", q.logout.as_slice()),
        ("quick.reboot", q.reboot.as_slice()),
        ("quick.poweroff", q.poweroff.as_slice()),
        ("quick.keep_awake.toggle", q.keep_awake.toggle.as_slice()),
        ("quick.night_light.toggle", q.night_light.toggle.as_slice()),
        ("quick.wifi_more", q.wifi_more.as_deref().unwrap_or(no_more)),
        ("quick.vpn_more", q.vpn_more.as_deref().unwrap_or(no_more)),
        ("quick.mixer", q.mixer.as_deref().unwrap_or(no_more)),
    ] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        // spawn refuses an argument with a NUL in it: refused here, with the reason, never at a click.
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    if alpheus_common::local_time::parse_clock(&q.dnd_until).is_none() {
        return Err(format!("quick.dnd_until: expected a local time HH:MM (0:00 to 23:59), not {:?}", q.dnd_until));
    }
    for (key, t) in [("quick.keep_awake", &q.keep_awake), ("quick.night_light", &q.night_light)] {
        if t.toggle.is_empty() && !t.state.is_empty() {
            return Err(format!("{key}.state without a toggle (the row shows only with one)"));
        }
        state_form(&t.state).map_err(|m| format!("{key}.state: {m}"))?;
    }
    if !q.kbd_backlight_dir.is_absolute() {
        return Err("quick.kbd_backlight_dir must be an absolute path".into());
    }
    if !q.rfkill_dir.is_absolute() {
        return Err("quick.rfkill_dir must be an absolute path".into());
    }
    Ok(())
}

pub use alpheus_common::power_menu::{
    POWER_COUNTDOWN_MAX, POWER_ENTRIES_MAX, POWER_NAME_MAX, POWER_SLEEP_WORDS, PowerConfig, PowerEntryConfig, check_power, sleep_word,
};
