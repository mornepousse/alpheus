//! `RawToggle`, a `[quick]` toggle as bar.toml writes it, and the daemon's checks of it.

use crate::backends::power::keep_awake::KeepAwake;
use crate::config::toggle_state::state_form;
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub(super) struct RawToggle {
    toggle: Option<Vec<String>>,
    state: Option<String>,
}

impl RawToggle {
    /// The daemon's checks of `[quick] keep_awake` and `night_light` (`check_quick`), word for word:
    /// a blank program, an argument with a NUL, a `state` without a `toggle`, a `state` in no known
    /// form; `key` is `quick.keep_awake` or `quick.night_light`. None when there is no `toggle` (the
    /// tile is hidden).
    pub(super) fn checked(self, key: &str) -> Result<Option<KeepAwake>, String> {
        let toggle = self.toggle.unwrap_or_default();
        let state = self.state.unwrap_or_default();
        if toggle.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}.toggle: the program is blank"));
        }
        if toggle.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}.toggle: an argument holds a NUL"));
        }
        if toggle.is_empty() && !state.is_empty() {
            return Err(format!("{key}.state without a toggle (the row shows only with one)"));
        }
        state_form(&state).map_err(|m| format!("{key}.state: {m}"))?;
        Ok((!toggle.is_empty()).then_some(KeepAwake { toggle, state }))
    }
}
