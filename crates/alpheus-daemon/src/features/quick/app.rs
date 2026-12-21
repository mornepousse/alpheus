//! The quick settings panel's wiring: opens the panel, feeds it what the daemon knows, and carries out
//! what it asks.
//!
//! Never: put the Wi-Fi password in a command's arguments or format it with `Debug`, put a VPN profile
//!   in a log line, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("A Wi-Fi attempt on a new network outlives
//!   the quick panel")

use super::taken::{
    bluez_left, open_current, opened_sound, panel_bt, panel_live, panel_vpn, panel_wifi, taken_bt, taken_headset, taken_sinks, taken_vpn,
    taken_wifi,
};
use crate::backlight::{self, Reread};
use crate::config::{ModuleId, QuickConfig};
use crate::deadline::DeadlineTimer;
use crate::features::launcher::host::toggle_is_debounced;
use crate::features::notify::app::unix_now;
use crate::features::power::{PowerAction, PowerEntry, app::countdown_log};
use crate::features::quick::dnd::{dnd_request, dnd_word};
use crate::features::quick::{self, Backlight, Focus, Live, Quick, QuickAction, Toggle};
use crate::features::wifi::{Outcome, WifiFollow, followed, resumed, run_each, starts_attempt, wifi_closed, wifi_scope};
use crate::grid::Target;
use crate::kbd_backlight::{self, Kbd, KbdReread};
use crate::keys::Key;
use crate::log::write as log;
use crate::popup::{Anchor as PopupAnchor, Input, ModulePopup, PopupBody, PopupClose, PopupOps, PopupPointer};
use crate::rfkill::{self, Airplane};
use crate::sources::dbus::wifi::WifiTap;
use crate::state::Msg;
use crate::system::{BtScope, BtView, Headset, Sink, VpnScope, VpnState, WifiScope, WifiState};
use crate::wayland::App;
use alpheus_common::exec::{ExecError, Executor};
use alpheus_common::launcher_ipc::{QuickVerb, Reply, Request};
use smithay_client_toolkit::reexports::client::QueueHandle;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// The quick panel's state beyond the model, one field of `App`: what the glue shares with the
/// source threads, the connection it acts on and the attempt it still follows.
///
/// `pub(crate)` means visible inside the daemon only; the fields below are written that way for the
/// other files of the daemon that reach them (`bt_app.rs`, `shield/app.rs`).
pub(crate) struct QuickApp {
    /// The quick panel's timer: armed only while the panel is open and a re-read
    /// (150 ms, 300 ms), the reboot question (3 s) or a Wi-Fi deadline is pending, or a Bluetooth
    /// call's 30 s deadline (suspended while a code shows), its 4 s `failed` or the 3 s forget
    /// question; closed, only for an attempt still followed
    /// (`QuickApp::wifi_follow`).
    pub(crate) timer: DeadlineTimer,
    /// Shared with the sound thread (`pipewire::SoundTap`): the panel reads the sinks at open and
    /// asks for them while open. None without a sound source.
    pub(crate) sound_tap: Option<Arc<crate::pipewire::SoundTap>>,
    /// Shared with the D-Bus thread (`sources::dbus::wifi::WifiTap`): what the open quick panel
    /// shows of the Wi-Fi. None without the quick module or the network domain.
    pub(crate) wifi_tap: Option<Arc<WifiTap>>,
    /// Shared with the D-Bus thread (`sources::dbus::bt::BtTap`): what the open quick panel shows
    /// of Bluetooth. None without the quick module or the Bluetooth domain.
    pub(crate) bt_tap: Option<Arc<crate::sources::dbus::bt::BtTap>>,
    /// Shared with the D-Bus thread (`sources::dbus::vpn::VpnTap`): what the open quick panel shows
    /// of the VPNs. None without the quick module or the network domain.
    pub(crate) vpn_tap: Option<Arc<crate::sources::dbus::vpn::VpnTap>>,
    /// The quick panel's acting Bluetooth connection (bt_app.rs): only while the Bluetooth detail
    /// is open or a call is in flight. None at rest.
    pub(crate) bt_act: Option<crate::sources::dbus::bt_act::BtAct>,
    /// Its fd's source on the loop, while it lives.
    pub(crate) bt_source: Option<smithay_client_toolkit::reexports::calloop::RegistrationToken>,
    /// An attempt on a new network still followed once the panel closed: the Wi-Fi stays read for
    /// it until it ends. None at rest.
    pub(crate) wifi_follow: Option<WifiFollow>,
    /// When `alpheus-launch --quick` last opened the panel; None once it closed, or when a click
    /// opened it. A verb inside TOGGLE_DEBOUNCE of it is the same key press again.
    pub(crate) verb_opened: Option<Instant>,
}

impl QuickApp {
    /// Nothing shared yet, nothing pending. Written out (not derived) so the guardrail that lists
    /// every timer still counts this one.
    pub(crate) fn new() -> QuickApp {
        QuickApp {
            timer: DeadlineTimer::new(),
            sound_tap: None,
            wifi_tap: None,
            bt_tap: None,
            vpn_tap: None,
            bt_act: None,
            bt_source: None,
            wifi_follow: None,
            verb_opened: None,
        }
    }
}

/// Airplane mode as the radios' switches say, read now (at open, and TOGGLE_REREAD after a radio
/// command); nothing read with `[quick] airplane = false`. None hides the row.
pub(crate) fn airplane_at_open(c: &QuickConfig) -> Option<Airplane> {
    if !c.airplane {
        return None;
    }
    rfkill::read(&c.rfkill_dir).map(|r| r.state())
}

/// Whether a verb arriving at `now` is the key press that opened the panel again (Hyprland
/// re-fires a press bind; `launcher::host::TOGGLE_DEBOUNCE`, as Mod+Space): ignored rather than
/// closing it. Only a verb-opened panel (`opened`) is guarded.
pub(crate) fn verb_debounced(opened: Option<Instant>, now: Instant) -> bool {
    match opened {
        Some(at) => toggle_is_debounced(now.saturating_duration_since(at)),
        None => false,
    }
}

/// Spawns `argv` for the open panel `q` (None: none open), never waiting: the log line,
/// `"quick: <what>"`, or `"quick: <what> could not start (<kind word>)"` once per program per open
/// (its row stays), the program itself never named. A
/// connection whose nmcli never started (NotFound) ends its attempt at once: nothing to follow.
pub(crate) fn spawn_logged(exec: &dyn Executor, q: Option<&mut Quick>, argv: &[String], what: &str) -> Option<String> {
    let (program, args) = argv.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    log_spawn(exec.spawn(program, &args), q, program, what)
}

/// The line of one spawn's `result`: see `spawn_logged`.
pub(crate) fn log_spawn(result: Result<(), ExecError>, q: Option<&mut Quick>, program: &str, what: &str) -> Option<String> {
    match result {
        Ok(()) => Some(format!("quick: {what}")),
        Err(e) => {
            let first = match q {
                Some(q) => {
                    if e == ExecError::NotFound && starts_attempt(what) {
                        q.wifi.never_started();
                    }
                    if e == ExecError::NotFound && what == "vpn up" {
                        q.vpn.never_started();
                    }
                    q.note_failure(program)
                }
                None => true,
            };
            first.then(|| format!("quick: {what} could not start ({})", crate::log::exec_word(&e)))
        }
    }
}

/// Spawns `argv` with the open password field's bytes and a newline on its standard input, never as an argument; the field closes right after, its buffer wiped,
/// whatever happened. The log line: `"quick: <what>"`, never the password, never the SSID. nmcli
/// not found ends the attempt at once; any other error may come after it started (it closed its
/// input early): the attempt stays, never retried, and ends by NetworkManager's word or its timeout.
pub(crate) fn quick_spawn_secret(exec: &dyn Executor, q: &mut Quick, argv: &[String], what: &str) -> Option<String> {
    let started = match (argv.split_first(), q.wifi.password()) {
        (Some((program, args)), Some(secret)) => {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            Some((program.clone(), exec.spawn_with_input(program, &args, &[secret.bytes(), b"\n"])))
        }
        _ => None,
    };
    q.wifi.password_sent();
    match started {
        Some((_, Ok(()))) => Some(format!("quick: {what}")),
        Some((program, Err(e))) => {
            if e == ExecError::NotFound {
                q.wifi.never_started();
            }
            q.note_failure(&program).then(|| format!("quick: {what} could not start or take its input ({})", crate::log::exec_word(&e)))
        }
        None => None,
    }
}

/// The quick panel's row of `popup::POPUPS`.
pub(crate) const OPS: PopupOps = PopupOps {
    kind: ModulePopup::Quick,
    toggle: App::quick_toggle_at,
    key: App::quick_key,
    pointer: App::quick_pointer,
    // The slider levels still waiting for their window are sent before the body goes.
    flush: App::quick_flush,
    // Whatever the reason: the sound thread back to its own scope, the panel's timer gone.
    closed: App::quick_closed,
};

impl App {
    /// Whether `quick` is in `modules`.
    pub(crate) fn quick_enabled(&self) -> bool {
        self.bar.config.modules.contains(&ModuleId::Quick)
    }

    /// Whether the open popup is the quick panel.
    pub(crate) fn quick_shown(&self) -> bool {
        matches!(self.popup_body(), Some(PopupBody::Quick(_)))
    }

    /// The backlight as the panel shows it: the OSD's device and directory, read once.
    fn quick_backlight(&self) -> Option<Backlight> {
        let o = &self.bar.config.osd;
        backlight::named_level(&o.backlight_dir, &o.backlight).map(|(device, percent)| Backlight { device, percent })
    }

    /// The keyboard backlight, read once at open; nothing read with `[quick] kbd_backlight = false`.
    fn quick_kbd(&self) -> Option<Kbd> {
        let c = &self.bar.config.quick;
        if !c.kbd_backlight {
            return None;
        }
        kbd_backlight::find(&c.kbd_backlight_dir)
    }

    /// A configured toggle's state, read now; None without its toggle.
    pub(crate) fn quick_toggle_state(&self, t: Toggle) -> Option<bool> {
        let c = t.config(&self.bar.config.quick);
        if c.toggle.is_empty() {
            return None;
        }
        alpheus_common::toggle_state::read(&c.state, Path::new("/proc"), &|k| std::env::var_os(k))
    }

    /// The bar a verb opens under: the focused output's, else the first configured one.
    pub(crate) fn verb_bar(&self) -> Option<&crate::wayland::Surface> {
        let (_, focused) = self.bubbles_target();
        if let Some(name) = focused.as_deref()
            && let Some(bar) = self.surfaces.iter().find(|s| s.name == name && s.configured)
        {
            return Some(bar);
        }
        self.surfaces.iter().find(|s| s.configured)
    }

    /// The verb's anchor: the last cell of the bar on the focused output (the positioner slides the
    /// panel left into the output), else of the first configured bar.
    pub(crate) fn quick_anchor(&self) -> Option<PopupAnchor> {
        let s = self.verb_bar()?;
        // The width of the last painted grid, or 1 for a bar not painted yet; never 0, so that
        // `columns - 1` below cannot go below zero.
        let columns = s.last.as_ref().map_or(1, |g| g.width()).max(1);
        Some(PopupAnchor { output: s.name.clone(), start: columns - 1, end: columns })
    }

    /// A press on the volume, network or Bluetooth module: the panel under it, on that module's
    /// section.
    fn quick_toggle_at(&mut self, qh: &QueueHandle<App>, anchor: PopupAnchor, target: &Target) {
        self.quick_toggle(qh, Some(anchor), Focus::of(target));
    }

    /// ↑ ↓ ← →, Space, Enter, Escape, Home, End; the repeat tells a held key.
    fn quick_key(&mut self, k: Key) {
        let (repeat, now) = (self.keyboard.repeat, Instant::now());
        let action = self.quick_with(|q, live| q.key(live, k, repeat, now));
        self.quick_action(action);
    }

    /// A press acts on its row; the wheel steps a slider or moves the window.
    fn quick_pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) {
        let now = Instant::now();
        let action = match (kind, cell) {
            (PopupPointer::Press(b), Some(c)) => self.quick_with(|q, live| q.press(live, c, b, now)),
            (PopupPointer::Motion, Some(c)) => self.quick_with(|q, live| q.hover(live, c)),
            (PopupPointer::Scroll(steps), _) => self.quick_with(|q, live| q.scroll(live, cell, steps, now)),
            _ => QuickAction::Nothing,
        };
        self.quick_action(action);
    }

    /// Toggles the panel: open, it closes (a second click, or the verb again). `anchor`: the clicked
    /// module's cells, the keyboard taken with a grab; None (the verb): under the right end of the
    /// bar on the focused output, the keyboard taken without one.
    pub(crate) fn quick_toggle(&mut self, qh: &QueueHandle<App>, anchor: Option<PopupAnchor>, focus: Focus) {
        if self.quick_shown() {
            self.popup_close(if anchor.is_some() { PopupClose::OutsideClick } else { PopupClose::Verb });
            return;
        }
        if !self.quick_enabled() {
            return;
        }
        let (anchor, input) = match anchor {
            Some(a) => (a, Input::Grab),
            None => match self.quick_anchor() {
                Some(a) => (a, Input::Keys),
                None => {
                    log("quick: no bar to open under");
                    return;
                }
            },
        };
        // `let ... else` takes the value out of the `Some`, or runs the block, which must leave the
        // function: no bar of that name, so no panel.
        let Some(i) = self.surfaces.iter().position(|s| s.name == anchor.output) else { return };
        let room = self.popup_room(i).1.saturating_sub(1);
        // From here the sound thread publishes the list (Scope::Panel): every way out below, and
        // every close, goes back through `quick_closed`.
        let (sinks, headset) = quick_open_sound(self);
        self.shield_before_panel();
        let built = quick_build(self, focus, sinks, headset, room);
        let Some((q, rows, what)) = built else {
            self.quick_closed();
            log("quick: nothing to show");
            return;
        };
        let (columns, height) = rows.cells();
        if self.popup_open(qh, anchor, PopupBody::Quick(Box::new(q)), columns, height, input) {
            self.quick.verb_opened = if input == Input::Keys { Some(Instant::now()) } else { None };
            self.popup_paint(rows);
            log(&format!("quick shown ({what})"));
            self.quick_resume();
            self.quick_wifi_sync();
            self.quick_bt_sync();
            self.quick_vpn_sync();
            self.shield_panel_sync();
            // A `failed` shown at open expires after its 4 s (the panel's timer follows the view).
            self.quick_timer_sync();
        } else {
            self.quick_closed();
        }
    }

    /// The panel just opened takes back an attempt still followed (`resumed`): its "…" tag,
    /// its timer, the detail when asked for (its rescan), the D-Bus thread's reading kept.
    fn quick_resume(&mut self) {
        let action = match self.popup.as_mut().map(|p| &mut p.body) {
            Some(PopupBody::Quick(q)) => match self.quick.wifi_follow.take() {
                Some(f) => resumed(q, f),
                None => return,
            },
            _ => return,
        };
        self.quick_action(action);
    }

    /// `alpheus-launch --quick [sound]`, answered before the launcher's guard
    /// (`features/launcher/socket_glue.rs`, `watch_connection`): toggles the panel on the focused output, the keyboard without a grab;
    /// a verb within TOGGLE_DEBOUNCE of the verb's own open is ignored. Done, also
    /// without the module (nothing opens).
    pub(crate) fn quick_verb(&mut self, request: &Request) -> Reply {
        let Request::Quick(verb) = request else { return Reply::Done };
        if !self.quick_enabled() {
            log("quick: asked, but the quick module is not in modules");
            return Reply::Done;
        }
        if self.quick_shown() && verb_debounced(self.quick.verb_opened, Instant::now()) {
            log("quick: toggle debounced");
            return Reply::Done;
        }
        let focus = match verb {
            QuickVerb::Top => Focus::Top,
            QuickVerb::Sound => Focus::Sound,
            QuickVerb::Wifi => Focus::Wifi,
            QuickVerb::Bluetooth => Focus::Bluetooth,
            QuickVerb::Vpn => Focus::Vpn,
            QuickVerb::Shield => Focus::Shield,
            QuickVerb::Dnd => Focus::Dnd,
            QuickVerb::Battery => Focus::Battery,
        };
        let qh = self.qh.clone();
        self.quick_toggle(&qh, None, focus);
        Reply::Done
    }

    /// `f` on the open panel and what it reads; Nothing when the panel is not open.
    pub(crate) fn quick_with(&mut self, f: impl FnOnce(&mut Quick, &Live) -> QuickAction) -> QuickAction {
        // Taking these fields out of `self` at once lets the borrow checker see that the popup (changed
        // by `f`) and the bar and do-not-disturb state (only read to build `live`) are different things.
        let App { popup, bar, dnd_timed, auto, .. } = self;
        let live = panel_live(bar, &dnd_timed.model, auto);
        match popup.as_mut().map(|p| &mut p.body) {
            Some(PopupBody::Quick(q)) => {
                let before = counting_entry(q);
                let action = f(q, &live);
                log_countdown(before, q);
                action
            }
            _ => QuickAction::Nothing,
        }
    }

    /// Carries out what the model asked for: a command spawned, a repaint, the panel closed, or the
    /// hand-off to the Bluetooth, do-not-disturb and Shield wiring. The one place an action is done.
    pub(crate) fn quick_action(&mut self, action: QuickAction) {
        match action {
            QuickAction::Nothing => {}
            QuickAction::Redraw => self.quick_refresh(),
            QuickAction::Close => self.popup_close(PopupClose::Escape),
            QuickAction::Run { argv, what } => run_each(self, &[(argv, what)]),
            QuickAction::RunEach(each) => run_each(self, &each),
            QuickAction::PortalLogin => crate::features::portal::login(self),
            QuickAction::NightLight => crate::features::auto::night_toggle_now(self),
            QuickAction::Center(ask) => self.quick_center(ask),
            QuickAction::RunAndClose { argv, what } => {
                crate::features::power::app::quick_spawn_scoped(self, &argv, &what);
                self.popup_close(PopupClose::Activated);
            }
            QuickAction::RunSecret { argv, what } => {
                self.quick_send_secret(&argv, &what);
                self.quick_refresh();
            }
            // The acting connection (bt_app.rs), opened for a call when BlueZ has an adapter.
            QuickAction::Bluetooth(orders) => {
                self.bt_run(orders);
                self.quick_refresh();
            }
            // The one path (`notify/app.rs`): persisted, given to the server; it repaints this panel.
            QuickAction::ToggleDnd => {
                let on = !self.dnd;
                self.set_dnd(on);
                log(&format!("quick: do not disturb {}", if on { "on" } else { "off" }));
            }
            // Shield mode (shield/app.rs): a switch repaints through its publish (the row says `…`); an
            // allow or a refusal changes only the panel's own state, repainted here: one paint either way.
            QuickAction::Shield(ask) => {
                let before = self.bar.shield;
                self.shield_ask(ask);
                if self.bar.shield == before {
                    self.quick_refresh();
                }
            }
            QuickAction::ChargeLimit(full) => {
                if self.battery.ask_charge_limit(full) {
                    log("quick: charge limit asked");
                }
            }
            // The detail's choice, as the CLI would send it (`notify/app.rs`).
            QuickAction::Dnd(c) => {
                let until = self.bar.config.quick.dnd_until_hm();
                match dnd_request(c, until, unix_now() as i64) {
                    Some(r) => match self.notifications_verb(&r) {
                        Reply::Error(m) => log(&format!("quick: do not disturb refused ({m})")),
                        _ => log(&format!("quick: do not disturb {}", dnd_word(c, until))),
                    },
                    None => log("quick: do not disturb refused (no such local time)"),
                }
                self.quick_refresh();
            }
        }
    }

    /// Spawns `argv` through the daemon's executor, never waiting: `spawn_logged`.
    pub(crate) fn quick_spawn(&mut self, argv: &[String], what: &str) {
        let App { popup, exec, .. } = self;
        let q = match popup.as_mut().map(|p| &mut p.body) {
            Some(PopupBody::Quick(q)) => Some(q.as_mut()),
            _ => None,
        };
        if let Some(line) = spawn_logged(exec.as_ref(), q, argv, what) {
            log(&line);
        }
    }

    /// The open password field handed to nmcli (`quick_spawn_secret`), then the panel repainted.
    fn quick_send_secret(&mut self, argv: &[String], what: &str) {
        let App { popup, exec, .. } = self;
        let Some(PopupBody::Quick(q)) = popup.as_mut().map(|p| &mut p.body) else { return };
        if let Some(line) = quick_spawn_secret(exec.as_ref(), q, argv, what) {
            log(&line);
        }
    }

    /// After anything that may change what the panel shows (a key, a press, a sound or profile
    /// message, a do-not-disturb change, a re-read): fitted, rebuilt and painted (`popup_draw`
    /// commits nothing when the rows did not change), the timer re-synced. Nothing left to show:
    /// the panel closes.
    pub(crate) fn quick_refresh(&mut self) {
        if !self.quick_shown() {
            return;
        }
        let rows = {
            let App { popup, bar, dnd_timed, auto, .. } = &mut *self;
            let live = panel_live(bar, &dnd_timed.model, auto);
            match popup.as_mut().map(|p| &mut p.body) {
                Some(PopupBody::Quick(q)) => {
                    let before = counting_entry(q);
                    q.fit(&live);
                    log_countdown(before, q);
                    if q.is_empty(&live) { None } else { Some(quick::rows(&live, q)) }
                }
                _ => None,
            }
        };
        match rows {
            Some(r) => self.popup_paint(r),
            None => self.popup_close(PopupClose::ItemGone),
        }
        self.quick_timer_sync();
        self.quick_wifi_sync();
        self.quick_bt_sync();
        self.quick_vpn_sync();
        self.shield_panel_sync();
    }

    /// The timer follows the panel's earliest pending re-read, question or Wi-Fi deadline; with the
    /// panel closed, only a followed attempt's; none when nothing is pending.
    pub(crate) fn quick_timer_sync(&mut self) {
        let at = match self.popup_body() {
            Some(PopupBody::Quick(q)) => q.deadline(),
            _ => self.quick.wifi_follow.as_ref().map(WifiFollow::deadline),
        };
        self.quick.timer.sync_opt(self.loop_handle.as_ref(), at, App::quick_tick);
    }

    /// The D-Bus thread follows what the open panel shows of the Wi-Fi: its row,
    /// or its detail (and while a connection is under way); with no panel, only a followed attempt's
    /// detail; else nothing. A change wakes the thread once; the same scope again,
    /// nothing.
    pub(crate) fn quick_wifi_sync(&self) {
        let Some(tap) = &self.quick.wifi_tap else { return };
        let panel = match self.popup_body() {
            Some(PopupBody::Quick(q)) => q.wifi_scope(),
            _ => WifiScope::Closed,
        };
        tap.set(wifi_scope(panel, self.quick.wifi_follow.as_ref()));
    }

    /// The D-Bus thread follows what the open panel shows of the VPNs: the row's
    /// state, or the detail's lists (and while a connection is under way); closed, nothing. A change
    /// wakes the thread once; the same scope again, nothing.
    pub(crate) fn quick_vpn_sync(&self) {
        let Some(tap) = &self.quick.vpn_tap else { return };
        tap.set(match self.popup_body() {
            Some(PopupBody::Quick(q)) => q.vpn_scope(),
            _ => VpnScope::Closed,
        });
    }

    /// The follower's `outcome` (`followed`), logged; the tap and the timer then
    /// follow it: re-armed on its deadline while it waits (it may move to ACTIVATION_BOUND), both
    /// let go once it ended.
    fn quick_follow(&mut self, outcome: Outcome) {
        let App { exec, quick, .. } = self;
        for line in followed(exec.as_ref(), &mut quick.wifi_follow, outcome) {
            log(&line);
        }
        self.quick_wifi_sync();
        self.quick_timer_sync();
    }

    /// The timer fired (calloop callback; its source is dropped): the slider levels that waited
    /// for their window sent, the due re-reads, then a refresh.
    pub(crate) fn quick_tick(app: &mut App, now: Instant) {
        app.quick.timer.fired();
        let (mut due, device, kbd) = match app.popup_body_mut() {
            // The devices' names only for a re-read that is due: no String cloned on the other ticks.
            Some(PopupBody::Quick(q)) => {
                let due = q.due(now);
                let device = due.backlight.then(|| q.backlight.as_ref().map(|b| b.device.clone())).flatten();
                let kbd = due.kbd.then(|| q.kbd.as_ref().map(|k| k.device.clone())).flatten();
                (due, device, kbd)
            }
            _ => {
                // No panel: a followed attempt's timeout.
                if let Some(outcome) = app.quick.wifi_follow.as_mut().map(|f| f.due(now)) {
                    app.quick_follow(outcome);
                }
                return;
            }
        };
        if let Some(why) = due.wifi_failed {
            log(&format!("quick: wifi connection failed ({why})"));
        }
        if let Some(why) = due.vpn_failed {
            log(&format!("quick: vpn connection failed ({why})"));
        }
        // A Bluetooth call's deadline: its pairing cancelled, its answer forgotten, `failed`.
        for line in &due.bt_logs {
            log(line);
        }
        app.bt_run(std::mem::take(&mut due.bt_orders));
        for a in &due.run {
            let QuickAction::Run { argv, what } = a else {
                app.quick_action(a.clone());
                continue;
            };
            app.quick_spawn(argv, what);
        }
        // The device shown, re-read: one failed read keeps the row.
        let dir = &app.bar.config.osd.backlight_dir;
        // `then` gives Some(..) only for a re-read that is due; `map_or` reads the device when there
        // is one and says it is `Gone` when there is none.
        let level = due.backlight.then(|| device.as_deref().map_or(Reread::Gone, |d| backlight::reread(dir, d)));
        let kbd_dir = &app.bar.config.quick.kbd_backlight_dir;
        let kbd_level = due.kbd.then(|| kbd.as_deref().map_or(KbdReread::Gone, |d| kbd_backlight::reread(kbd_dir, d)));
        let airplane = due.airplane.then(|| airplane_at_open(&app.bar.config.quick));
        // One entry per toggle: Some(its state, read now) when its re-read is due, else None.
        let states = Toggle::ALL.map(|t| due.toggles[t.index()].then(|| app.quick_toggle_state(t)));
        if due.shield_failed {
            app.shield_failed_due(now);
        }
        if let Some(PopupBody::Quick(q)) = app.popup_body_mut() {
            if let Some(level) = level {
                q.set_backlight(level);
            }
            if let Some(level) = kbd_level {
                q.set_kbd_reread(level);
            }
            // A read with no radio left hides the row.
            if let Some(a) = airplane {
                q.set_airplane(a);
            }
            for (t, on) in Toggle::ALL.into_iter().zip(states).filter_map(|(t, on)| Some((t, on?))) {
                q.set_toggle(t, on);
            }
        }
        app.quick_refresh();
    }

    /// The panel is closing (`popup_close`, before its body goes): the slider levels still waiting
    /// for their window are sent now, never lost; an attempt on a new network handed to the follower,
    /// the D-Bus thread's reading left as it is (never Closed in between).
    pub(crate) fn quick_flush(&mut self) {
        let (leaving, waiting, follow) = match self.popup_body_mut() {
            Some(PopupBody::Quick(q)) => (q.bt_leaving(), q.flush(), WifiFollow::leaving(&mut q.wifi)),
            _ => return,
        };
        if follow.is_some() {
            self.quick.wifi_follow = follow;
        }
        // A code question rejected, the pairing cancelled, discovery stopped while
        // the connection still exists (`quick_closed` then unregisters the agent and closes it).
        self.bt_run(leaving);
        for a in waiting {
            if let QuickAction::Run { argv, what } = a {
                self.quick_spawn(&argv, &what);
            }
        }
    }

    /// The panel went, whatever closed it (`popup_close`), or never opened: the sound thread back
    /// to its own scope, the timer gone, unless an attempt is still followed (then the Wi-Fi stays
    /// read and the timer stays on that attempt's deadline alone).
    pub(crate) fn quick_closed(&mut self) {
        self.quick.verb_opened = None;
        if let Some(tap) = &self.quick.sound_tap {
            tap.close();
        }
        if let Some(tap) = &self.quick.wifi_tap {
            wifi_closed(tap, self.quick.wifi_follow.as_ref());
        }
        // Nothing of Bluetooth outlives the panel: the D-Bus thread reads nothing, the agent goes.
        if let Some(tap) = &self.quick.bt_tap {
            tap.set(BtScope::Closed);
        }
        self.bt_close();
        // Nothing of the blocked devices outlives the panel.
        self.shield_panel_closed();
        // Nothing of the VPNs outlives the panel either (no follower: its attempt goes with it).
        if let Some(tap) = &self.quick.vpn_tap {
            tap.set(VpnScope::Closed);
        }
        let at = self.quick.wifi_follow.as_ref().map(WifiFollow::deadline);
        self.quick.timer.sync_opt(self.loop_handle.as_ref(), at, App::quick_tick);
    }

    /// A bar message before anyone else reads it: a sound message's sink list and a Wi-Fi state go to
    /// the open panel, or are dropped (the bar never keeps either); a Wi-Fi state may open the detail
    /// (with its rescan), end an attempt or ask for a cleanup, done here. With no panel, a Wi-Fi state
    /// goes to a followed attempt. True when the open panel shows what it carries:
    /// the caller refreshes it after the bar took it.
    pub(crate) fn quick_take(&mut self, m: &mut Msg) -> bool {
        // Both taken always, so the bar never keeps either; the headset first: it
        // reads `sinks` as the panel-scope marker.
        let (headset, sinks) = (taken_headset(m), taken_sinks(m));
        if let Some(PopupBody::Quick(q)) = self.popup_body_mut() {
            if let Some(sinks) = sinks {
                q.set_sinks(sinks);
            }
            if let Some(h) = headset {
                q.set_headset(h);
            }
        }
        if let Some((open, state)) = taken_wifi(m) {
            quick_take_wifi(self, open, state);
        }
        if let Some((open, view)) = taken_bt(m) {
            quick_take_bt(self, open, view);
        }
        // The VPN state goes to the open panel only, dropped with none (never kept by the bar).
        if let Some((open, state)) = taken_vpn(m) {
            quick_take_vpn(self, open, state);
        }
        self.quick_bt_sync();
        self.quick_vpn_sync();
        self.quick_shown()
            && matches!(m, Msg::Sound(_) | Msg::Profile(_) | Msg::Wifi { .. } | Msg::Bluetooth(_) | Msg::Bt { .. } | Msg::Vpn { .. })
    }
}

/// A Wi-Fi state taken from the bar: to the open panel, or to a followed attempt.
fn quick_take_wifi(app: &mut App, open: Option<u64>, state: Option<WifiState>) {
    let now = Instant::now();
    let current = app.quick.wifi_tap.as_ref().map(|t| t.snapshot().1);
    let App { popup, bar, dnd_timed, quick, auto, .. } = &mut *app;
    let news = match popup.as_mut().map(|p| &mut p.body) {
        Some(PopupBody::Quick(q)) => panel_wifi(q, &panel_live(bar, &dnd_timed.model, auto), open, state, current, now),
        _ => {
            // The follower's open is the one the tap still has (it never went Closed).
            if open_current(open, current)
                && let Some(outcome) = quick.wifi_follow.as_mut().map(|f| f.set_state(state))
            {
                app.quick_follow(outcome);
            }
            None
        }
    };
    if let Some(news) = news {
        if let Some(why) = news.failed {
            log(&format!("quick: wifi connection failed ({why})"));
        }
        app.quick_action(news.action);
    }
}

/// A Bluetooth view taken from the bar: to the open panel; BlueZ gone drops the connection.
fn quick_take_bt(app: &mut App, open: Option<u64>, view: Option<BtView>) {
    let now = Instant::now();
    let current = app.quick.bt_tap.as_ref().map(|t| t.snapshot().1);
    // BlueZ gone or replaced: the connection let go first, so nothing the panel orders next
    // reaches the old owner; the next need opens one on the new owner.
    if bluez_left(open, view.as_ref(), current) {
        app.bt_drop();
    }
    let App { popup, bar, dnd_timed, auto, .. } = &mut *app;
    let action = match popup.as_mut().map(|p| &mut p.body) {
        Some(PopupBody::Quick(q)) => panel_bt(q, &panel_live(bar, &dnd_timed.model, auto), open, view, current, now),
        _ => None,
    };
    if let Some(action) = action {
        app.quick_action(action);
    }
}

/// A VPN state taken from the bar: to the open panel only, dropped with none.
fn quick_take_vpn(app: &mut App, open: Option<u64>, state: Option<VpnState>) {
    let now = Instant::now();
    let current = app.quick.vpn_tap.as_ref().map(|t| t.snapshot().1);
    let App { popup, bar, dnd_timed, auto, .. } = &mut *app;
    let news = match popup.as_mut().map(|p| &mut p.body) {
        Some(PopupBody::Quick(q)) => panel_vpn(q, &panel_live(bar, &dnd_timed.model, auto), open, state, current, now),
        _ => None,
    };
    if let Some(news) = news {
        if let Some(why) = news.failed {
            log(&format!("quick: vpn connection failed ({why})"));
        }
        app.quick_action(news.action);
    }
}

/// The sound thread's list of sinks and the headset, taken at the open; both empty with no tap.
fn quick_open_sound(app: &mut App) -> (Vec<Sink>, Option<Headset>) {
    let opened = app.quick.sound_tap.as_ref().map(|t| t.open());
    match opened {
        Some(s) => {
            let (sinks, headset, redraw) = opened_sound(&mut app.bar, s);
            if redraw {
                app.dirty = true;
            }
            (sinks, headset)
        }
        None => (Vec::new(), None),
    }
}

/// The panel's state at the open, its rows and what it shows; `None` when it is empty.
fn quick_build(
    app: &mut App,
    focus: Focus,
    sinks: Vec<Sink>,
    headset: Option<Headset>,
    room: u16,
) -> Option<(Quick, crate::list::Boxed, String)> {
    let backlight = app.quick_backlight();
    let toggles = [app.quick_toggle_state(Toggle::KeepAwake), app.quick_toggle_state(Toggle::NightLight)];
    let live = quick::live_with(&app.bar, &app.dnd_timed.model, crate::features::auto::night_row_now(&app.auto));
    let mut q = Quick::new(focus, &live, sinks, backlight, toggles, room);
    q.set_headset(headset);
    q.set_kbd(app.quick_kbd());
    q.set_airplane(airplane_at_open(&app.bar.config.quick));
    // The one stat of the open: the Wi-Fi QR program beside the daemon.
    q.wifi.share = crate::features::wifi::qr_program(std::env::current_exe(), Path::is_file);
    if q.is_empty(&live) {
        None
    } else {
        let rows = quick::rows(&live, &q);
        let what = quick::describe(&live, &q);
        Some((q, rows, what))
    }
}

/// The row the panel's session countdown is on, if one runs.
fn counting_entry(q: &Quick) -> Option<PowerEntry> {
    q.counting().map(|c| PowerEntry::Session(c.session))
}

/// Logs the countdown's start or cancel across a call, with the ⏻ menu's fixed lines
/// (`power: countdown power off`, `power: countdown cancelled`). Its end logs nothing here: the
/// run is logged by `spawn_logged`.
fn log_countdown(before: Option<PowerEntry>, q: &Quick) {
    if let Some(line) = countdown_log(before, counting_entry(q), PowerAction::Nothing) {
        log(&line);
    }
}

#[cfg(test)]
mod tests;
