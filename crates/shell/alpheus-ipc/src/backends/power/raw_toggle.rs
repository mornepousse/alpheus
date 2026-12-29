//! `RawToggle`, a `[quick]` toggle as bar.toml writes it, and the daemon's checks of it.

use crate::backends::power::keep_awake::KeepAwake;
use alpheus_common::config::toggle_state::state_form;
use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub(super) struct RawToggle {
    #[serde(default, deserialize_with = "optional")]
    toggle: Option<Argv>,
    state: Option<String>,
}

impl RawToggle {
    /// The daemon's checks of `[quick] keep_awake` and `night_light` (`check_quick`), word for word:
    /// a `state` without a `toggle`, a `state` in no known form; `key` is `quick.keep_awake` or
    /// `quick.night_light`. None when there is no `toggle` (the tile is hidden).
    pub(super) fn checked(self, key: &str) -> Result<Option<KeepAwake>, String> {
        let state = self.state.unwrap_or_default();
        if self.toggle.is_none() && !state.is_empty() {
            return Err(format!("{key}.state without a toggle (the row shows only with one)"));
        }
        state_form(&state).map_err(|m| format!("{key}.state: {m}"))?;
        Ok(self.toggle.map(|toggle| KeepAwake { toggle, state }))
    }
}
