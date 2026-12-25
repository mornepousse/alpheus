//! `[power]`: the ⏻ menu's own settings and their check, shared by the daemon and the center.
//!
//! The daemon is `bar.toml`'s loader; the control center's Power tab reads the same
//! `[[power.entry]]` rows.
//!
//! Never:
//! - read a file or run anything: the loaders parse, this checks;
//! - let a row name sleep or the screens' power (`POWER_SLEEP_WORDS`;
//!   docs/decisions.md, "A user row of the power menu never sleeps");
//! - put a name, an icon or a command in an error message: a row is named by its position.
//!
//! See: docs/features/quick-settings.md, docs/configuration.md (`[power]`).

pub mod entry;

use entry::PowerEntryConfig;
use serde::Deserialize;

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

/// `[power]`: the ⏻ menu's own settings. Absent: the four `[quick]` rows.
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

/// `[power]` checked: the countdowns in range, at most 8 rows, each with a name of 1 to 24
/// printable characters, an icon of one, a non-empty `run` whose program is not blank, no NUL, and
/// no sleep word. A message names a row by its position, never its name or command.
pub fn check_power(p: &PowerConfig) -> Result<(), String> {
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
