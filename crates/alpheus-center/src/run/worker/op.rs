//! `Op`, one action the worker runs, and the domains it touches.

use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::run::worker::domain::Domain;
use alpheus_common::backends::network::wifi::enter_owned::WifiEnterOwned;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::sound::node_ref::NodeRef;
use alpheus_common::exec::argv::Argv;
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_ipc::launcher_ipc::verbs::night_set::NightSet;

/// An action that changes something outside alpheus. The worker runs it; `Op::domains` says which
/// reads it makes stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    SetVolume(NodeRef, u8),
    SetDefault(u32),
    SetBrightness(u8),
    SetWifi(bool),
    SetBluetooth(bool),
    /// Connects or disconnects the paired device at this address.
    BtConnect {
        mac: String,
        on: bool,
    },
    /// Blocks (`true`) or unblocks the three radio types: the quick panel's `rfkill` line.
    SetAirplane(bool),
    /// Brings a VPN profile up or down, by uuid: the panel's `nmcli connection up|down uuid` line.
    Vpn {
        uuid: String,
        up: bool,
    },
    /// Joins, leaves or reconnects a Wi-Fi network: the panel's `nmcli` line for its kind.
    WifiEnter(WifiEnterOwned),
    /// One rescan, asked when the Network tab is shown (never on its period).
    WifiRescan,
    /// Starts the QR program with the panel's line (`share_argv`).
    WifiShare(Vec<String>),
    /// Asks the daemon to open the captive portal's login page.
    PortalLogin,
    SetDnd(bool),
    /// Do not disturb on for a while or until a time (the six durations of Home).
    SetDndUntil(DndEnd),
    /// The keyboard backlight's own level on the LED named.
    SetKbd(String, u8),
    /// Flips a node's mute (`m` on the Sound tab).
    ToggleMute(NodeRef),
    /// Presses `[quick] night_light`'s toggle; `now_on` is the state aimed for.
    ToggleNightLight {
        now_on: bool,
    },
    /// Toggles "Keep awake"; `now_on` is the state aimed for, known at the
    /// time of the action (so the success message doesn't depend on a
    /// stale read arriving in the meantime).
    ToggleKeepAwake {
        now_on: bool,
    },
    SetProfile(String),
    Power(PowerAction),
    /// The Power tab's charge limit button: charge to 100 % once (`true`), or keep the limit.
    BatteryAsk(bool),
    /// A `[[power.entry]]` row of the power menu, by position, run as the menu runs it.
    PowerEntry(usize),
    /// Display setting, tried by the daemon: answered once the compositor
    /// has, its 15 s trial then open there.
    TryDisplays(Plan),
    /// The night light's `auto`, `on` or `off`, asked of the daemon.
    NightSet(NightSet),
    /// Keeps the daemon's trial.
    KeepDisplays,
    /// Reverts the daemon's trial.
    RevertDisplays,
    /// Asks the daemon to switch Shield mode (`shield toggle`); answered once it has started.
    ShieldToggle,
    /// Allows the blocked USB device of this id in the daemon's last listing.
    ShieldAllow(u32),
    /// Restarts or clears a user unit (never a system one: those run in the TUI's own window).
    UnitUser(UnitAction, String),
    /// A change, a reset or a question about the Settings tab's rows, asked of the daemon.
    Settings(SettingsOp),
    /// Asks the alpheus daemon to re-read its failed-units count; answered by `Update::Poke`.
    FailedRefresh,
    /// Puts the bug report on the clipboard: the text on the copy program's standard input.
    Copy {
        argv: Argv,
        text: String,
    },
}

impl Op {
    /// Domains whose display this action changes (optimistic display):
    /// their reads are ignored while it's in flight.
    pub fn domains(&self) -> &'static [Domain] {
        match self {
            Op::SetVolume(NodeRef::DefaultSink, _) => &[Domain::Volume, Domain::Audio],
            Op::ToggleMute(NodeRef::DefaultSource) => &[Domain::Audio],
            Op::SetVolume(NodeRef::Id(_) | NodeRef::DefaultSource, _) | Op::SetDefault(_) | Op::ToggleMute(_) => {
                &[Domain::Audio, Domain::Volume]
            }
            Op::SetBrightness(_) => &[Domain::Brightness],
            Op::SetWifi(_) => &[Domain::Network],
            Op::SetBluetooth(_) => &[Domain::Bluetooth],
            Op::BtConnect { .. } => &[Domain::Bluetooth, Domain::Paired],
            Op::SetAirplane(_) => &[Domain::Airplane],
            Op::Vpn { .. } => &[Domain::Vpn],
            Op::WifiEnter(_) => &[Domain::Wifi, Domain::Network],
            Op::SetDnd(_) | Op::SetDndUntil(_) => &[Domain::Dnd],
            Op::ToggleKeepAwake { .. } => &[Domain::KeepAwake],
            Op::SetKbd(..) => &[Domain::KbdBacklight],
            Op::ToggleNightLight { .. } => &[Domain::NightQuick],
            Op::SetProfile(_) => &[Domain::Profiles],
            Op::TryDisplays(_) | Op::KeepDisplays | Op::RevertDisplays => &[Domain::Displays],
            Op::BatteryAsk(_) => &[Domain::Battery],
            Op::ShieldToggle | Op::ShieldAllow(_) => &[Domain::Shield],
            Op::NightSet(_) => &[Domain::NightAuto],
            Op::UnitUser(..) => &[Domain::Failed],
            Op::Settings(_) => &[Domain::Settings],
            Op::Power(_)
            | Op::PowerEntry(_)
            | Op::FailedRefresh
            | Op::Copy { .. }
            | Op::WifiRescan
            | Op::WifiShare(_)
            | Op::PortalLogin => &[],
        }
    }
}
