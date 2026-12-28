//! `SessionCommands`, what the control center reads of bar.toml's `[quick]` and `[power]`.

use crate::backends::power::action::PowerAction;
use crate::backends::power::keep_awake::KeepAwake;
use crate::backends::power::raw_toggle::RawToggle;
use crate::config::power_menu::{PowerConfig, check_power};
use crate::local_time::wall_clock::parse_clock;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// `[quick]`'s four session commands, run as given and never through a shell (an empty one hides
/// its action), and the other `[quick]` and `[power]` keys the control center reads as the panel
/// does. The daemon's `QuickConfig` takes its defaults from here, so the bar and the control center
/// cannot drift apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCommands {
    pub lock: Vec<String>,
    pub logout: Vec<String>,
    pub reboot: Vec<String>,
    pub poweroff: Vec<String>,
    /// `[quick] keep_awake`, as the daemon reads it; None when it has no `toggle` (the daemon
    /// hides its row, and the control center hides its tile).
    pub keep_awake: Option<KeepAwake>,
    /// `[quick] night_light`, read as `keep_awake` is; None when it has no `toggle`.
    pub night_light: Option<KeepAwake>,
    /// `[quick] kbd_backlight`: false hides the keyboard backlight row.
    pub kbd_backlight: bool,
    /// `[quick] kbd_backlight_dir` (absolute): where the LEDs are listed, read and never written.
    pub kbd_backlight_dir: PathBuf,
    /// `[quick] airplane`: false hides the airplane mode row.
    pub airplane: bool,
    /// `[quick] rfkill_dir` (absolute): where the radios' switches are listed, read and never written.
    pub rfkill_dir: PathBuf,
    /// `[quick] dnd_until` as `(hour, minute)`: the do-not-disturb choice `Until`.
    pub dnd_until: (u32, u32),
    /// `[power]`: the menu's own rows and countdown.
    pub power: PowerConfig,
}

impl Default for SessionCommands {
    /// Neutral: the lock by `alpheus-lock`, reboot and power off through systemd, no log out.
    fn default() -> Self {
        let argv = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        SessionCommands {
            lock: argv(&["alpheus-lock"]),
            logout: Vec::new(),
            reboot: argv(&["systemctl", "reboot"]),
            poweroff: argv(&["systemctl", "poweroff"]),
            keep_awake: None,
            night_light: None,
            kbd_backlight: true,
            kbd_backlight_dir: PathBuf::from("/sys/class/leds"),
            airplane: true,
            rfkill_dir: PathBuf::from("/sys/class/rfkill"),
            dnd_until: (8, 0),
            power: PowerConfig::default(),
        }
    }
}

/// The `[quick]` keys this module reads; every other key of bar.toml is the daemon's business.
#[derive(Deserialize, Default)]
struct RawFile {
    quick: Option<RawQuick>,
    power: Option<PowerConfig>,
}

#[derive(Deserialize, Default)]
struct RawQuick {
    lock: Option<Vec<String>>,
    logout: Option<Vec<String>>,
    reboot: Option<Vec<String>>,
    poweroff: Option<Vec<String>>,
    keep_awake: Option<RawToggle>,
    night_light: Option<RawToggle>,
    kbd_backlight: Option<bool>,
    kbd_backlight_dir: Option<PathBuf>,
    airplane: Option<bool>,
    rfkill_dir: Option<PathBuf>,
    dnd_until: Option<String>,
}

/// A directory key: the given path, which must be absolute (the daemon's word), else the default.
fn absolute(key: &str, given: Option<PathBuf>, default: PathBuf) -> Result<PathBuf, String> {
    match given {
        None => Ok(default),
        Some(p) if p.is_absolute() => Ok(p),
        Some(_) => Err(format!("{key} must be an absolute path")),
    }
}

impl SessionCommands {
    /// From bar.toml's text: a key that is absent keeps its default, one that is given (even
    /// empty) is kept as is. Unreadable or invalid text is an error, and `load` falls back on the
    /// defaults, like the daemon's own fallback: a `keep_awake` or `night_light` the daemon's
    /// `check_quick` refuses, a `kbd_backlight_dir` or `rfkill_dir` that is not absolute, a
    /// `dnd_until` that is not a local time, a `[power]` that `check_power` refuses.
    pub fn from_text(s: &str) -> Result<SessionCommands, String> {
        let raw: RawFile = toml::from_str(s).map_err(|e| e.message().to_string())?;
        let q = raw.quick.unwrap_or_default();
        let d = SessionCommands::default();
        Ok(SessionCommands {
            lock: q.lock.unwrap_or(d.lock),
            logout: q.logout.unwrap_or(d.logout),
            reboot: q.reboot.unwrap_or(d.reboot),
            poweroff: q.poweroff.unwrap_or(d.poweroff),
            keep_awake: q.keep_awake.map(|t| t.checked("quick.keep_awake")).transpose()?.flatten(),
            night_light: q.night_light.map(|t| t.checked("quick.night_light")).transpose()?.flatten(),
            kbd_backlight: q.kbd_backlight.unwrap_or(d.kbd_backlight),
            kbd_backlight_dir: absolute("quick.kbd_backlight_dir", q.kbd_backlight_dir, d.kbd_backlight_dir)?,
            airplane: q.airplane.unwrap_or(d.airplane),
            rfkill_dir: absolute("quick.rfkill_dir", q.rfkill_dir, d.rfkill_dir)?,
            dnd_until: match q.dnd_until {
                None => d.dnd_until,
                Some(t) => {
                    parse_clock(&t).ok_or_else(|| format!("quick.dnd_until: expected a local time HH:MM (0:00 to 23:59), not {t:?}"))?
                }
            },
            power: {
                let p = raw.power.unwrap_or_default();
                check_power(&p)?;
                p
            },
        })
    }

    /// bar.toml at `path`. Absent: the defaults and no message; unreadable or invalid: the
    /// defaults and a message (the bar then runs on its defaults too).
    pub fn load(path: &Path) -> (SessionCommands, Option<String>) {
        match crate::files::read::read_bounded(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (SessionCommands::default(), None),
            Err(e) => (SessionCommands::default(), Some(format!("bar.toml unreadable: {e}"))),
            Ok(s) => match SessionCommands::from_text(&s) {
                Ok(c) => (c, None),
                Err(m) => (SessionCommands::default(), Some(format!("bar.toml invalid: {m}"))),
            },
        }
    }

    /// The configured command of `a`.
    pub(super) fn command(&self, a: PowerAction) -> &[String] {
        match a {
            PowerAction::Lock => &self.lock,
            PowerAction::Logout => &self.logout,
            PowerAction::Reboot => &self.reboot,
            PowerAction::Poweroff => &self.poweroff,
        }
    }

    /// Whether the Power tab offers `a`: when its command has a program (an empty one, or one
    /// whose program is blank, hides the action).
    pub fn shows(&self, a: PowerAction) -> bool {
        self.command(a).first().is_some_and(|p| !p.trim().is_empty())
    }
}
