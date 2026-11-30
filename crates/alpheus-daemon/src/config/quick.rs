//! `[quick]` and `[power]`, with their checks.

use super::*;

/// The largest `[quick] step`, in percent.
pub const QUICK_STEP_MAX: u8 = 25;
/// The longest process name `/proc/<pid>/comm` holds (TASK_COMM_LEN − 1).
pub const COMM_MAX: usize = 15;

/// One configured toggle of the panel: the command its row runs, and where its
/// state is read from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleConfig {
    /// Run as given, never through a shell; empty: the row is hidden.
    pub toggle: Vec<String>,
    /// "", "file:<path>" or "process:<name>" (`state_form`).
    pub state: String,
}

/// `[quick]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuickConfig {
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
    /// networks, VPN, hotspot. None: absent from bar.toml, resolved at load time
    /// (`resolve_wifi_more`); an empty list hides the row.
    pub wifi_more: Option<Vec<String>>,
    /// The VPN detail's `More…`, run as given: editing a profile, a secret. None:
    /// absent from bar.toml, resolved at load time (`resolve_vpn_more`); an empty list hides the row.
    pub vpn_more: Option<Vec<String>>,
    /// The `Mixer…` row, run as given. None: absent from bar.toml, resolved at load time
    /// (`resolve_mixer`; an unresolved config, a test's default, shows no row); an empty list
    /// hides the row.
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
}

impl Default for QuickConfig {
    /// Neutral defaults: the session's lock through logind (hypridle or swayidle run the
    /// lock command), reboot and power off through systemd, no logout and no toggle.
    fn default() -> Self {
        // The session commands are alpheus-common's: the control center's Power tab runs the same.
        let session = alpheus_common::backends::SessionCommands::default();
        QuickConfig {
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
            dnd_until: "08:00".into(),
            kbd_backlight: true,
            kbd_backlight_dir: PathBuf::from("/sys/class/leds"),
            airplane: true,
            rfkill_dir: PathBuf::from("/sys/class/rfkill"),
        }
    }
}

/// `[quick] wifi_more` absent from bar.toml: the launcher's terminal (launcher.toml's `terminal`),
/// then "nmtui". Given (even empty): kept as is.
pub fn resolve_wifi_more(q: &mut QuickConfig, terminal: &[String]) {
    if q.wifi_more.is_none() {
        q.wifi_more = Some(in_terminal(terminal, "nmtui"));
    }
}

/// `[quick] vpn_more` absent from bar.toml: the launcher's terminal, then "nmtui-edit". Given (even
/// empty): kept as is.
pub fn resolve_vpn_more(q: &mut QuickConfig, terminal: &[String]) {
    if q.vpn_more.is_none() {
        q.vpn_more = Some(in_terminal(terminal, "nmtui-edit"));
    }
}

/// `[quick] mixer` absent from bar.toml: the launcher's terminal, then "wiremix". Given (even
/// empty): kept as is. Not looked up on `$PATH`: the panel has no such lookup, and a missing
/// wiremix is a terminal that closes at once.
pub fn resolve_mixer(q: &mut QuickConfig, terminal: &[String]) {
    if q.mixer.is_none() {
        q.mixer = Some(in_terminal(terminal, "wiremix"));
    }
}

fn in_terminal(terminal: &[String], program: &str) -> Vec<String> {
    terminal.iter().cloned().chain(std::iter::once(program.to_string())).collect()
}

/// A toggle's `state`, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateForm {
    /// "": the row shows `·`.
    Unknown,
    /// "file:<path>": on while the file exists. The path starts with `/`, `~/` or
    /// `$XDG_RUNTIME_DIR/`, the only two expansions (`quick/state.rs`'s `expand`).
    File(String),
    /// "process:<name>": on while a process with that `comm` runs.
    Process(String),
}

/// `state` as written in bar.toml; Err: why it is refused (without the key, which the caller adds).
pub fn state_form(s: &str) -> Result<StateForm, String> {
    if s.is_empty() {
        return Ok(StateForm::Unknown);
    }
    if let Some(path) = s.strip_prefix("file:") {
        let anchored = path.starts_with('/') || path.starts_with("~/") || path.starts_with("$XDG_RUNTIME_DIR/");
        if !anchored {
            return Err(format!("the file must be an absolute path (\"/…\", \"~/…\" or \"$XDG_RUNTIME_DIR/…\"), not {path:?}"));
        }
        if path.chars().any(char::is_control) {
            return Err(format!("the file path holds a control character: {path:?}"));
        }
        return Ok(StateForm::File(path.to_string()));
    }
    if let Some(name) = s.strip_prefix("process:") {
        if name.is_empty() || name.len() > COMM_MAX {
            return Err(format!("a process name is 1 to {COMM_MAX} bytes (as /proc/<pid>/comm keeps it), not {name:?}"));
        }
        if name.contains('/') || name.chars().any(char::is_control) {
            return Err(format!("a process name has no '/' nor control character: {name:?}"));
        }
        return Ok(StateForm::Process(name.to_string()));
    }
    Err(format!("expected \"\", \"file:<path>\" or \"process:<name>\", not {s:?}"))
}

/// `[quick]` checked: `step` in range; every non-empty command with a non-blank program and no NUL; a toggle's
/// `state` only with its `toggle`, and in one of the three forms.
pub(super) fn check_quick(q: &QuickConfig) -> Result<(), String> {
    if !(1..=QUICK_STEP_MAX).contains(&q.step) {
        return Err(format!("quick.step {} out of range 1 to {QUICK_STEP_MAX}", q.step));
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

/// At most this many `[[power.entry]]` rows.
pub const POWER_ENTRIES_MAX: usize = 8;
/// The longest countdown, in seconds (`[power] countdown` and a row's own).
pub const POWER_COUNTDOWN_MAX: u8 = 30;
/// The longest row name, in characters.
pub const POWER_NAME_MAX: usize = 24;
/// The words a user row's command may never hold, any case, anywhere in any argument: alpheus
/// never handles sleep or the screens' power (docs/decisions.md, "A user row of the power menu
/// never sleeps").
///
/// The fourth, `dpm`, is the stem of the screens' power word: a guardrail (`tests/guardrails.rs`, "No
/// output power management anywhere") forbids that word in every source, so its stem is matched
/// instead, which catches it and its spellings without naming it; a guardrail test outside the
/// sources checks the word itself.
///
/// The last two: niri's action that turns the screens off and the `wlopm` tool. Sway's
/// `output … power off` is not here: its words are too common to spot without refusing harmless
/// rows.
pub const POWER_SLEEP_WORDS: [&str; 6] = ["suspend", "hibernate", "hybrid-sleep", "dpm", "power-off-monitors", "wlopm"];

/// `[power]`: the ⏻ menu's own settings. Absent: the four `[quick]` rows, as before.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PowerConfig {
    /// Seconds counted after a confirming activation, 0 to 30; 0 is off.
    pub countdown: u8,
    /// false hides the four fixed rows (Lock, Log out, Reboot, Power off).
    pub builtins: bool,
    /// `[[power.entry]]`: the user's rows, after the fixed ones, in file order.
    pub entry: Vec<PowerEntryConfig>,
}

impl Default for PowerConfig {
    fn default() -> Self {
        PowerConfig { countdown: 0, builtins: true, entry: Vec::new() }
    }
}

/// One `[[power.entry]]`: a row of the user's own in the ⏻ menu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerEntryConfig {
    /// The row's label, 1 to 24 characters.
    pub name: String,
    /// One character; None shows `•`.
    #[serde(default)]
    pub icon: Option<String>,
    /// The argv run as given, never through a shell; not empty.
    pub run: Vec<String>,
    /// Asks first, as Reboot and Power off do.
    #[serde(default)]
    pub confirm: bool,
    /// This row's own countdown, 0 to 30, over the global one.
    #[serde(default)]
    pub countdown: Option<u8>,
}

/// `[power]` checked: the countdowns in range, at most 8 rows, each with a name of 1 to 24
/// printable characters, an icon of one, a non-empty `run` whose program is not blank, no NUL, and
/// no sleep word. A message names a row by its position, never its name or command.
pub(super) fn check_power(p: &PowerConfig) -> Result<(), String> {
    if p.countdown > POWER_COUNTDOWN_MAX {
        return Err(format!("power.countdown {} out of range 0 to {POWER_COUNTDOWN_MAX} s", p.countdown));
    }
    if p.entry.len() > POWER_ENTRIES_MAX {
        return Err(format!("power.entry: at most {POWER_ENTRIES_MAX} (got {})", p.entry.len()));
    }
    for (i, e) in p.entry.iter().enumerate() {
        let at = i + 1;
        let name = e.name.chars().count();
        if !(1..=POWER_NAME_MAX).contains(&name) || e.name.trim().is_empty() {
            return Err(format!("power.entry {at}: name must be 1 to {POWER_NAME_MAX} characters"));
        }
        if e.name.chars().any(|c| c.is_control() || crate::text::invisible(c)) {
            return Err(format!("power.entry {at}: name holds a control character"));
        }
        if let Some(icon) = &e.icon {
            let mut chars = icon.chars();
            let one = chars.next().filter(|c| !c.is_control() && !c.is_whitespace() && !crate::text::invisible(*c));
            if one.is_none() || chars.next().is_some() {
                return Err(format!("power.entry {at}: icon must be one character"));
            }
        }
        if e.run.is_empty() {
            return Err(format!("power.entry {at}: run empty (expected: [\"program\", \"argument\", …])"));
        }
        if e.run.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("power.entry {at}: the program is blank"));
        }
        if e.run.iter().any(|a| a.contains('\0')) {
            return Err(format!("power.entry {at}: an argument holds a NUL"));
        }
        // The word found, from the fixed list, and never the argument, which may be a path or a
        // command naming the user.
        if let Some(w) = e.run.iter().find_map(|a| sleep_word(a)) {
            return Err(format!("power.entry {at}: an argument of run contains \"{w}\" (a row never sleeps nor powers the screens)"));
        }
        if e.countdown.is_some_and(|c| c > POWER_COUNTDOWN_MAX) {
            return Err(format!("power.entry {at}: countdown out of range 0 to {POWER_COUNTDOWN_MAX} s"));
        }
    }
    Ok(())
}

/// The first of `POWER_SLEEP_WORDS` that `arg` holds, any case; None when it holds none.
pub fn sleep_word(arg: &str) -> Option<&'static str> {
    let arg = arg.to_lowercase();
    POWER_SLEEP_WORDS.into_iter().find(|w| arg.contains(w))
}
