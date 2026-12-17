//! The quick panel's inputs and outputs: where it opens, the live view it reads, and the actions and
//! questions it hands back.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

use super::*;

/// Where the panel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The first row: the bare verb.
    Top,
    /// The volume row: a click on the volume module, or `--quick sound`.
    Sound,
    /// The Wi-Fi detail, open at once (its list reads `…` until the state arrives): a click on the
    /// network module, or `--quick wifi`. Without a Wi-Fi device, the first row.
    Wifi,
    /// The Bluetooth row, its detail opened: a click on the Bluetooth
    /// module, or `--quick bluetooth`. Without a Bluetooth row, the first row.
    Bluetooth,
    /// The VPN detail, open at once (`…` until the state arrives): `--quick vpn`. Without a VPN
    /// profile, the first row.
    Vpn,
    /// The Shield detail: a click on the `shield` glyph, or `--quick shield`. Without the row, the
    /// first row.
    Shield,
    /// The Battery row, no detail: a click on the battery module, or `--quick battery`.
    Battery,
    /// The do-not-disturb detail: `--quick dnd`.
    Dnd,
}

impl Focus {
    /// The section a left click on `target` opens.
    pub fn of(target: &Target) -> Focus {
        match target {
            Target::Module(ModuleId::Volume) => Focus::Sound,
            Target::Module(ModuleId::Network) => Focus::Wifi,
            Target::Module(ModuleId::Bluetooth) => Focus::Bluetooth,
            Target::Module(ModuleId::Shield) => Focus::Shield,
            Target::Module(ModuleId::Battery) => Focus::Battery,
            _ => Focus::Top,
        }
    }
}

/// The backlight as the panel shows it: its device (`brightnessctl --device=`) and level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlight {
    pub device: String,
    pub percent: u8,
}

/// What the panel reads from the rest of the daemon, borrowed at each use (`live`).
#[derive(Debug, Clone, Copy)]
pub struct Live<'a> {
    /// pw-dump's state; None while it starts or is down (no volume, no microphone).
    pub sound: Option<&'a SoundState>,
    /// Do-not-disturb; None without the notifications module (no row).
    pub dnd: Option<bool>,
    /// The local `(hour, minute)` a timed do-not-disturb ends at; None when untimed or off.
    pub dnd_end: Option<(u8, u8)>,
    /// power-profiles-daemon's state; None while the system bus is down.
    pub profile: Option<&'a ProfileState>,
    pub config: &'a QuickConfig,
    /// `[power] builtins`: false hides the session row's four buttons, as it hides the menu's rows.
    pub session_builtins: bool,
    /// `[power] countdown`: the seconds Reboot and Power off count after their confirming press; 0: they run at once.
    pub session_countdown: u8,
    /// The bar's Bluetooth state; None while it is not read (no row).
    pub bluetooth: Option<&'a BtState>,
    /// Shield mode's view; None without `[shield]` (no row).
    pub shield: Option<crate::features::shield::ShieldView>,
    /// The bar's battery state; None while it is not read (no Battery row).
    pub battery: Option<&'a PowerState>,
    /// `[battery] charge_limit`: the Battery detail's button needs `Some(true)`.
    pub charge_limit: Option<bool>,
    /// `[auto] night_light`'s row text; None without the gamma global (the row is then the command's, or absent).
    pub night: Option<NightRow>,
    /// What the network's portal state asks of the Wi-Fi detail (`Log in…`, the connectivity check).
    pub portal: PortalAsk,
}

/// The bar's state as the panel reads it.
pub fn live<'a>(bar: &'a Bar, dnd: &Dnd) -> Live<'a> {
    live_with(bar, dnd, None)
}

/// `live`, with the native night light's row (`AutoApp::night_row`), which only the app can give.
pub fn live_with<'a>(bar: &'a Bar, dnd: &Dnd, night: Option<NightRow>) -> Live<'a> {
    // Do-not-disturb has a row only when the notifications module runs: without it there is no
    // server to mute. See docs/decisions.md, "Do not disturb shows in the quick panel only with the
    // notifications module".
    let dnd_shown = if bar.config.modules.contains(&ModuleId::Notifications) { Some(dnd.on) } else { None };
    Live {
        sound: match &bar.sound {
            Feed::Ready(s) => Some(s),
            _ => None,
        },
        dnd: dnd_shown,
        // A capture's do-not-disturb ends with the capture, not at a time, so it shows no `until`.
        dnd_end: match dnd.until {
            Some(until) if dnd.on && !dnd.by_sharing => {
                let t = LocalTime::from_epoch(until as i64);
                Some((t.hour, t.minute))
            }
            _ => None,
        },
        profile: match &bar.profile {
            Feed::Ready(p) => Some(p),
            _ => None,
        },
        config: &bar.config.quick,
        session_builtins: bar.config.power.builtins,
        session_countdown: bar.config.power.countdown,
        bluetooth: match &bar.bluetooth {
            Feed::Ready(s) => Some(s),
            _ => None,
        },
        shield: bar.shield,
        battery: match &bar.battery {
            Feed::Ready(p) => Some(p),
            _ => None,
        },
        charge_limit: bar.config.battery.charge_limit,
        night,
        portal: PortalAsk::of(&bar.network, &bar.config.network),
    }
}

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
        argv: Vec<String>,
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

/// The question the panel waits on for a second activation: "Reboot? ⏎", "Power off? ⏎", or a
/// Bluetooth device's "Forget? ⏎" (by object path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    Session(Session),
    Forget(String),
}

/// What a tick finds due (`Quick::due`): the re-reads to do, whether to repaint (the question
/// went, a slider back on the level read), and the slider levels that waited for their window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Due {
    pub backlight: bool,
    /// The keyboard backlight's re-read.
    pub kbd: bool,
    /// The radios' re-read (airplane mode), after a radio command.
    pub airplane: bool,
    pub toggles: [bool; Toggle::ALL.len()],
    pub redraw: bool,
    /// Commands to spawn; a session countdown that ended is a `RunAndClose` (the wiring closes the panel after it).
    pub run: Vec<QuickAction>,
    /// A Wi-Fi connection failed at this tick (the 20 s timeout): why, for the log.
    pub wifi_failed: Option<&'static str>,
    /// Bluetooth's log lines at this tick (an action's timeout), and its orders (a pairing
    /// cancelled, a call forgotten).
    pub bt_logs: Vec<String>,
    pub bt_orders: Vec<BtOrder>,
    /// A VPN connection failed at this tick (the 20 s timeout): why, for the log.
    pub vpn_failed: Option<&'static str>,
    /// The Shield row's `failed` ended at this tick: the wiring clears the model's and republishes.
    pub shield_failed: bool,
}

/// What a Wi-Fi state brought (`Quick::set_wifi`): the action to take (a rescan, a cleanup), and why
/// a connection failed, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNews {
    pub action: QuickAction,
    pub failed: Option<&'static str>,
}
