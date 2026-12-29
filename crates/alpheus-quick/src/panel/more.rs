//! The panel's `More…` and `Mixer…` rows: the user's command, or the matching tool.
//!
//! A command the user set runs as given, an absent one opens the managed window on the matching
//! tool (docs/decisions.md, "A tab opens in the managed window").

use crate::panel::quick_action::QuickAction;
use alpheus_common::exec::argv::{Argv, Override};
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_config::panels::quick_config::QuickConfig;

/// What a `More…`-like row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum More<'a> {
    /// `[]` in bar.toml: no row.
    Hidden,
    /// Set in bar.toml: run as given.
    Run(&'a Argv),
    /// Absent: the managed window on this tab and tool.
    Center(CenterAsk),
}

/// `set` (a `[quick]` key) against the door's `default`: absent opens the managed window, an empty
/// list hides the row, anything else runs as given.
pub fn more(set: &Override, default: CenterAsk) -> More<'_> {
    match set {
        Override::Default => More::Center(default),
        Override::Off => More::Hidden,
        Override::Run(argv) => More::Run(argv),
    }
}

impl More<'_> {
    /// Whether the row is drawn.
    pub fn shown(&self) -> bool {
        !matches!(self, More::Hidden)
    }

    /// The action of a press, the panel closing after it; `what` names a run in the log.
    pub fn action(&self, what: &str) -> QuickAction {
        match self {
            More::Hidden => QuickAction::Nothing,
            More::Run(argv) => QuickAction::RunAndClose { argv: argv.as_slice().to_vec(), what: what.into() },
            More::Center(ask) => QuickAction::Center(ask.clone()),
        }
    }
}

fn ask(tab: &str, tool: &str) -> CenterAsk {
    CenterAsk { tab: Some(tab.into()), then: Some(CenterThen::Tool(tool.into())) }
}

/// The Wi-Fi detail's `More…`: the network tab's own picker.
pub fn wifi(config: &QuickConfig) -> More<'_> {
    more(&config.wifi_more, ask("network", "network"))
}

/// The VPN detail's `More…`: the connection editor.
pub fn vpn(config: &QuickConfig) -> More<'_> {
    more(&config.vpn_more, ask("network", "connections"))
}

/// The `Mixer…` row.
pub fn mixer(config: &QuickConfig) -> More<'_> {
    more(&config.mixer, ask("sound", "mixer"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(tab: &str, tool: &str) -> QuickAction {
        QuickAction::Center(ask(tab, tool))
    }

    #[test]
    fn an_unset_more_opens_the_managed_window() {
        let c = QuickConfig::default();
        assert_eq!(wifi(&c).action("wifi more"), center("network", "network"));
        assert_eq!(vpn(&c).action("vpn more"), center("network", "connections"));
        assert_eq!(mixer(&c).action("mixer"), center("sound", "mixer"));
    }

    #[test]
    fn a_set_more_runs_as_given() {
        let argv = Argv::fixed(&["kitty", "-e", "nmtui"]);
        let c = QuickConfig { wifi_more: Override::Run(argv.clone()), ..QuickConfig::default() };
        assert_eq!(wifi(&c).action("wifi more"), QuickAction::RunAndClose { argv: argv.as_slice().to_vec(), what: "wifi more".into() });
    }

    #[test]
    fn an_empty_more_hides_the_row() {
        let c = QuickConfig { wifi_more: Override::Off, vpn_more: Override::Off, mixer: Override::Off, ..QuickConfig::default() };
        for m in [wifi(&c), vpn(&c), mixer(&c)] {
            assert!(!m.shown());
            assert_eq!(m.action("x"), QuickAction::Nothing);
        }
    }
}
