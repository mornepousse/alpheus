//! `QuickAction`, what a key, a press or the wheel asks of the wiring.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

use crate::details::bt::order::BtOrder;
use alpheus_common::dnd::choices::DndChoice;
use alpheus_common::exec::argv::Argv;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_vocab::shield::shield_ask::ShieldAsk;

/// What a key, a press or the wheel asks of the wiring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickAction {
    Nothing,
    Redraw,
    Close,
    /// The native night light's row was used: toggled by the app (`AutoApp::night_toggle`), then repainted.
    NightLight,
    /// Spawn `argv` (never waited for), then repaint. `what` names it in the log: a configured
    /// command's argv never reaches the log.
    Run {
        argv: Vec<String>,
        what: String,
    },
    /// `More…` and `Mixer…` left unset: the managed window on a tab and tool (`App::center_verb`),
    /// then the panel closes.
    Center(CenterAsk),
    /// A session button: spawn, then close the panel.
    RunAndClose {
        argv: Argv,
        what: String,
    },
    /// Do-not-disturb flips through `App::set_dnd`, the bell's and the verb's one path.
    ToggleDnd,
    /// Spawn `argv` with the open password field's bytes and a newline on its standard input, then
    /// close the field (its buffer wiped): `nmcli --ask`. The password is never
    /// in `argv`, nor anywhere in this action.
    RunSecret {
        argv: Vec<String>,
        what: String,
    },
    /// Calls on BlueZ's acting connection, or the agent's answers (`bt.rs`), in order.
    Bluetooth(Vec<BtOrder>),
    /// The Wi-Fi detail's `Log in…` (`PortalApp::open`, then the panel closes), and its rescan with the check.
    PortalLogin,
    /// Several `Run`s in order, each (argv, what it is for): the Wi-Fi detail's rescan and its connectivity check.
    RunEach(Vec<(Vec<String>, String)>),
    /// A choice of the do-not-disturb detail: the wiring applies it (`app.rs`; `dnd_request` in `dnd.rs`).
    Dnd(DndChoice),
    /// The battery detail's button: `true` asks the one-shot full charge, `false` the limit back
    /// (`app.rs`; `BatteryApp::ask_charge_limit`).
    ChargeLimit(bool),
    /// Shield mode's row or detail asks for a switch or an allow (`App::shield_switch`, `shield_allow`).
    Shield(ShieldAsk),
}
