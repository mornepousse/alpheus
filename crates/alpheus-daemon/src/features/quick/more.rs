//! The panel's `More…` and `Mixer…` rows: a command the user set runs as given, an absent one opens
//! the managed window on the matching tool (docs/decisions.md, "A tab opens in the managed window").

use super::QuickAction;
use crate::shell::host::PopupKind;
use crate::shell::popup::PopupClose;
use crate::wayland::App;
use alpheus_common::launcher_ipc::{CenterAsk, CenterThen, Request};
use alpheus_config::config::QuickConfig;

/// What a `More…`-like row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum More<'a> {
    /// `[]` in bar.toml: no row.
    Hidden,
    /// Set in bar.toml: run as given.
    Run(&'a [String]),
    /// Absent: the managed window on this tab and tool.
    Center(CenterAsk),
}

/// `set` (a `[quick]` key) against the door's `default`: absent opens the managed window, an empty
/// list hides the row, anything else runs as given.
pub fn more(set: Option<&[String]>, default: CenterAsk) -> More<'_> {
    match set {
        None => More::Center(default),
        Some([]) => More::Hidden,
        Some(argv) => More::Run(argv),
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
            More::Run(argv) => QuickAction::RunAndClose { argv: argv.to_vec(), what: what.into() },
            More::Center(ask) => QuickAction::Center(ask.clone()),
        }
    }
}

fn ask(tab: &str, tool: &str) -> CenterAsk {
    CenterAsk { tab: Some(tab.into()), then: Some(CenterThen::Tool(tool.into())) }
}

/// The Wi-Fi detail's `More…`: the network tab's own picker.
pub fn wifi(config: &QuickConfig) -> More<'_> {
    more(config.wifi_more.as_deref(), ask("network", "network"))
}

/// The VPN detail's `More…`: the connection editor.
pub fn vpn(config: &QuickConfig) -> More<'_> {
    more(config.vpn_more.as_deref(), ask("network", "connections"))
}

/// The `Mixer…` row.
pub fn mixer(config: &QuickConfig) -> More<'_> {
    more(config.mixer.as_deref(), ask("sound", "mixer"))
}

impl App {
    /// The managed window (`center/app.rs`), as `alpheus-launch --center` would ask it, then the
    /// panel closes.
    pub(super) fn quick_center(&mut self, ask: CenterAsk) {
        self.center_verb(&Request::Center(ask));
        self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::Activated);
    }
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
        let argv: Vec<String> = ["kitty", "-e", "nmtui"].map(String::from).into();
        let c = QuickConfig { wifi_more: Some(argv.clone()), ..QuickConfig::default() };
        assert_eq!(wifi(&c).action("wifi more"), QuickAction::RunAndClose { argv, what: "wifi more".into() });
    }

    #[test]
    fn an_empty_more_hides_the_row() {
        let c = QuickConfig { wifi_more: Some(vec![]), vpn_more: Some(vec![]), mixer: Some(vec![]), ..QuickConfig::default() };
        for m in [wifi(&c), vpn(&c), mixer(&c)] {
            assert!(!m.shown());
            assert_eq!(m.action("x"), QuickAction::Nothing);
        }
    }
}
