//! The quick settings panel's wiring: opens the panel, feeds it what the daemon knows, and carries out
//! what it asks.
//!
//! Never: put the Wi-Fi password in a command's arguments or format it with `Debug`, put a VPN profile
//!   in a log line, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("A Wi-Fi attempt on a new network outlives
//!   the quick panel")

mod center;
mod wifi_follow;
use wifi_follow::{WifiFollow, followed, resumed, run_each, wifi_closed, wifi_scope};
pub(super) mod out;
use out::Out;

use super::spawn::{How, quick_spawn_secret, start};
use crate::features::notify::verb as notify_verb;
use crate::features::quick::wifi::outcome::Outcome;
use crate::features::quick::{self};
use crate::shell::debounce::verb_debounced;
use crate::shell::host::ask::OpenAsk;
use crate::shell::host::popup_ask::PopupAsk;
use crate::shell::host::refusal::Refusal;
use crate::shell::host::types::Asked;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use crate::shell::popup::popups::{Popups, popup_room};
use crate::wayland::App;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_common::dnd::choices::dnd_request;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_common::radios::kbd_backlight::{self, Kbd, reread::KbdReread};
use alpheus_common::radios::rfkill::{self, airplane::Airplane};
use alpheus_config::panels::toggle::Toggle;
use alpheus_config::{bar::module_id::ModuleId, notify::osd_config::OsdConfig, panels::quick_config::QuickConfig};
use alpheus_popups::power::{PowerAction, PowerEntry, countdown_log};
use alpheus_quick::details::dnd::dnd_word;
use alpheus_quick::panel::backlight::Backlight;
use alpheus_quick::panel::focus::Focus;
use alpheus_quick::panel::live::Live;
use alpheus_quick::panel::quick::Quick;
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_quick::panel::taken::{
    bluez_left, open_current, opened_sound, panel_bt, panel_vpn, panel_wifi, taken_bt, taken_headset, taken_sinks, taken_vpn, taken_wifi,
};
use alpheus_sources::backlight::{self, Reread};
use alpheus_sources::bluetooth::bt_scope::BtScope;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::sink::Sink;
use alpheus_sources_dbus::nm::wifi::wifi_tap::WifiTap;
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;
use alpheus_vocab::popup::module_popup::ModulePopup;
use alpheus_vocab::popup::popup_kind::PopupKind;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// The quick panel's state beyond the model, one field of `App`: what the glue shares with the
/// source threads, the connection it acts on and the attempt it still follows.
///
/// `pub(crate)` means visible inside the daemon only; the fields below are written that way for the
/// other files of the daemon that reach them (`bt_app.rs`, `shield/app/mod.rs`).
pub(crate) struct QuickApp {
    /// The quick panel's timer: armed only while the panel is open and a re-read
    /// (150 ms, 300 ms), the reboot question (3 s) or a Wi-Fi deadline is pending, or a Bluetooth
    /// call's 30 s deadline (suspended while a code shows), its 4 s `failed` or the 3 s forget
    /// question; closed, only for an attempt still followed
    /// (`QuickApp::wifi_follow`).
    pub(crate) timer: DeadlineTimer,
    /// Shared with the sound thread (`pipewire::SoundTap`): the panel reads the sinks at open and
    /// asks for them while open. None without a sound source.
    pub(crate) sound_tap: Option<Arc<alpheus_sources::sound::pipewire::tap::SoundTap>>,
    /// Shared with the D-Bus thread (`sources::dbus::wifi::WifiTap`): what the open quick panel
    /// shows of the Wi-Fi. None without the quick module or the network domain.
    pub(crate) wifi_tap: Option<Arc<WifiTap>>,
    /// Shared with the D-Bus thread (`sources::dbus::bt::BtTap`): what the open quick panel shows
    /// of Bluetooth. None without the quick module or the Bluetooth domain.
    pub(crate) bt_tap: Option<Arc<alpheus_sources_dbus::bluetooth::bt_tap::BtTap>>,
    /// Shared with the D-Bus thread (`sources::dbus::vpn::VpnTap`): what the open quick panel shows
    /// of the VPNs. None without the quick module or the network domain.
    pub(crate) vpn_tap: Option<Arc<alpheus_sources_dbus::nm::vpn::vpn_tap::VpnTap>>,
    /// The quick panel's acting Bluetooth connection (bt_app.rs): only while the Bluetooth detail
    /// is open or a call is in flight. None at rest.
    pub(crate) bt_act: Option<alpheus_sources_dbus::bluetooth::bt_act::BtAct>,
    /// Its fd's source on the loop, while it lives.
    pub(crate) bt_source: Option<smithay_client_toolkit::reexports::calloop::RegistrationToken>,
    /// An attempt on a new network still followed once the panel closed: the Wi-Fi stays read for
    /// it until it ends. None at rest.
    pub(crate) wifi_follow: Option<WifiFollow>,
    /// When `alpheus-launch --quick` last opened the panel; None once it closed, or when a click
    /// opened it. A verb inside TOGGLE_DEBOUNCE of it is the same key press again.
    pub(crate) verb_opened: Option<Instant>,
    /// The ask in flight: whether the verb asked (no grab) and what the log says once it is open.
    /// None at rest; taken by `opened` or `quick_refused`.
    opening: Option<(bool, String)>,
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
            opening: None,
        }
    }
}

impl QuickApp {
    /// The host opened the panel (answered `Opened`): the ask's bookkeeping, then what a resumed
    /// attempt wants done (None: no ask was in flight). The root runs it, then `synced`.
    pub(crate) fn opened(&mut self, popup: &mut Popups) -> Option<QuickAction> {
        let (verb, what) = self.opening.take()?;
        self.verb_opened = if verb { Some(Instant::now()) } else { None };
        log(&format!("quick shown ({what})"));
        Some(self.resume(popup))
    }

    /// What a shown panel starts that needs only the popup: the Wi-Fi and VPN taps' scopes.
    pub(crate) fn synced(&self, popup: &Popups) {
        self.wifi_sync(popup);
        self.vpn_sync(popup);
    }

    /// What the root carries out after `next`: `next` itself while it asks something; once it asks
    /// nothing, the read of the blocked devices the panel wants (said once, after whatever changed it).
    pub(crate) fn then(&self, next: Out, popup: &mut Popups) -> Out {
        if next != Out::Nothing {
            return next;
        }
        if self.read_wanted(popup) { Out::ReadWanted } else { Out::Nothing }
    }

    /// The shown panel wants a read of the blocked devices (it opened on the detail, or the mode came
    /// on): said once. The root asks Shield for it (`map_quick`).
    pub(crate) fn read_wanted(&self, popup: &mut Popups) -> bool {
        match popup.body_mut() {
            Some(PopupBody::Quick(q)) => std::mem::take(&mut q.shield.read_wanted),
            _ => false,
        }
    }

    /// The host refused the panel (answered `Refused`): whether the sound thread, the taps and the
    /// shield's listing go back (the caller runs `quick_closed` and maps its `Out`). Only a later panel of the same
    /// pass takes the ask's place and owns all of that now: anything else that superseded it
    /// leaves it to close.
    pub(crate) fn refused(&mut self, why: Refusal) -> bool {
        if matches!(why, Refusal::Superseded(Asked::Popup(PopupKind::Module(ModulePopup::Quick)))) {
            return false;
        }
        self.opening = None;
        true
    }

    /// The timer follows the panel's earliest pending re-read, question or Wi-Fi deadline; with the
    /// panel closed, only a followed attempt's; none when nothing is pending.
    pub(crate) fn timer_sync(&mut self, popup: &Popups, handle: Option<&LoopHandle<'static, App>>) {
        let at = match popup.quick() {
            Some(q) => q.deadline(),
            None => self.wifi_follow.as_ref().map(WifiFollow::deadline),
        };
        self.timer.sync_opt(handle, at, App::quick_tick);
    }

    /// The D-Bus thread follows what the open panel shows of the Wi-Fi: its row,
    /// or its detail (and while a connection is under way); with no panel, only a followed attempt's
    /// detail; else nothing. A change wakes the thread once; the same scope again,
    /// nothing.
    pub(crate) fn wifi_sync(&self, popup: &Popups) {
        let Some(tap) = &self.wifi_tap else { return };
        let panel = popup.quick().map_or(WifiScope::Closed, Quick::wifi_scope);
        tap.set(wifi_scope(panel, self.wifi_follow.as_ref()));
    }

    /// The D-Bus thread follows what the open panel shows of the VPNs: the row's
    /// state, or the detail's lists (and while a connection is under way); closed, nothing. A change
    /// wakes the thread once; the same scope again, nothing.
    pub(crate) fn vpn_sync(&self, popup: &Popups) {
        let Some(tap) = &self.vpn_tap else { return };
        tap.set(popup.quick().map_or(VpnScope::Closed, Quick::vpn_scope));
    }

    /// The panel just opened takes back an attempt still followed (`resumed`): its "…" tag,
    /// its timer, the detail when asked for (its rescan), the D-Bus thread's reading kept. The
    /// action it asks for is the caller's to take.
    pub(crate) fn resume(&mut self, popup: &mut Popups) -> QuickAction {
        // The follow is taken only for a panel to take it: with none it stays where it is.
        let Some(q) = popup.quick_mut() else { return QuickAction::Nothing };
        match self.wifi_follow.take() {
            Some(f) => resumed(q, f),
            None => QuickAction::Nothing,
        }
    }
}

/// What the panel's open still needs once Shield's view is fresh (`quick_open`, run by the root).
#[derive(Debug, PartialEq)]
pub(crate) struct Open {
    anchor: PopupAnchor,
    input: Input,
    focus: Focus,
    sinks: Vec<Sink>,
    headset: Option<Headset>,
    room: u16,
}

/// The lines of the panel as it is drawn: the bar's state with the do-not-disturb state and the
/// native night row, so what a message follows (`follow_selection`) is what the user sees.
fn panel_live<'a>(
    bar: &'a alpheus_bar::state::bar::Bar,
    dnd: &alpheus_notify::dnd::Dnd,
    auto: &crate::features::auto::AutoApp,
) -> Live<'a> {
    quick::live_with(bar, dnd_read(dnd), crate::features::auto::night_row_now(auto))
}

/// What the panel reads of do-not-disturb, from the mode's own state: the panel's crate names no
/// other feature.
pub(crate) fn dnd_read(dnd: &alpheus_notify::dnd::Dnd) -> quick::DndRead {
    quick::DndRead::new(dnd.on, dnd.until, dnd.by_sharing)
}

/// The backlight as the panel shows it: the OSD's device and directory, read once.
fn backlight_at_open(osd: &OsdConfig) -> Option<Backlight> {
    backlight::named_level(&osd.backlight_dir, &osd.backlight).map(|(device, percent)| Backlight { device, percent })
}

/// The keyboard backlight, read once at open; nothing read with `[quick] kbd_backlight = false`.
fn kbd_at_open(c: &QuickConfig) -> Option<Kbd> {
    if !c.kbd_backlight {
        return None;
    }
    kbd_backlight::find(&c.kbd_backlight_dir)
}

/// A configured toggle's state, read now; None without its toggle.
pub(crate) fn toggle_state(quick: &QuickConfig, t: Toggle) -> Option<bool> {
    let c = t.config(quick);
    if c.toggle.is_empty() {
        return None;
    }
    alpheus_common::config::toggle_state::read(&c.state, Path::new("/proc"), &|k| std::env::var_os(k))
}

/// Airplane mode as the radios' switches say, read now (at open, and TOGGLE_REREAD after a radio
/// command); nothing read with `[quick] airplane = false`. None hides the row.
pub(crate) fn airplane_at_open(c: &QuickConfig) -> Option<Airplane> {
    if !c.airplane {
        return None;
    }
    rfkill::read(&c.rfkill_dir).map(|r| r.state())
}

impl App {
    /// Whether `quick` is in `modules`.
    pub(crate) fn quick_enabled(&self) -> bool {
        self.bar.config.modules.contains(&ModuleId::Quick)
    }

    /// The bar a verb opens under: the focused output's, else the first configured one.
    pub(crate) fn verb_bar(&self) -> Option<&crate::wayland::app::surface::Surface> {
        let (_, focused) = crate::features::notify::focused_output(&self.bar.compositor, &self.outputs);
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

    /// ↑ ↓ ← →, Space, Enter, Escape, Home, End; the repeat tells a held key.
    pub(crate) fn quick_key(&mut self, k: Key) -> Out {
        let (repeat, now) = (self.popup.keyboard().repeat(), Instant::now());
        let action = self.quick_with(|q, live| q.key(live, k, repeat, now));
        self.quick_action(action)
    }

    /// A press acts on its row; the wheel steps a slider or moves the window.
    pub(crate) fn quick_pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) -> Out {
        let now = Instant::now();
        let action = match (kind, cell) {
            (PopupPointer::Press(b), Some(c)) => self.quick_with(|q, live| q.press(live, c, b, now)),
            (PopupPointer::Motion, Some(c)) => self.quick_with(|q, live| q.hover(live, c)),
            (PopupPointer::Scroll(steps), _) => self.quick_with(|q, live| q.scroll(live, cell, steps, now)),
            _ => QuickAction::Nothing,
        };
        self.quick_action(action)
    }

    /// Toggles the panel: open, it closes (a second click, or the verb again). `anchor`: the clicked
    /// module's cells, the keyboard taken with a grab; None (the verb): under the right end of the
    /// bar on the focused output, the keyboard taken without one.
    pub(crate) fn quick_toggle(&mut self, anchor: Option<PopupAnchor>, focus: Focus) -> Out {
        if self.popup.quick().is_some() {
            self.popup.host_mut().close_popup(PopupKind::QUICK, if anchor.is_some() { PopupClose::OutsideClick } else { PopupClose::Verb });
            return Out::Nothing;
        }
        if !self.quick_enabled() {
            return Out::Nothing;
        }
        let (anchor, input) = match anchor {
            Some(a) => (a, Input::Grab),
            None => match self.quick_anchor() {
                Some(a) => (a, Input::Keys),
                None => {
                    log("quick: no bar to open under");
                    return Out::Nothing;
                }
            },
        };
        // `let ... else` takes the value out of the `Some`, or runs the block, which must leave the
        // function: no bar of that name, so no panel.
        let Some(i) = self.surfaces.iter().position(|s| s.name == anchor.output) else { return Out::Nothing };
        let room = popup_room(&self.surfaces[i], &self.outputs, self.bar.config.height).1.saturating_sub(1);
        // From here the sound thread publishes the list (Scope::Panel): every way out below, and
        // every close, goes back through `quick_closed`. Shield's view is made fresh first (the root
        // maps `before_panel`), then the root runs the rest (`quick_open`).
        let (sinks, headset) = quick_open_sound(self);
        let watched = self.theme.watch.as_ref().is_some_and(|w| w.shield_armed());
        Out::Open { watched, panel_open: self.popup.quick().is_some(), open: Open { anchor, input, focus, sinks, headset, room } }
    }

    /// The open's second half, once Shield's view is fresh: the panel built and asked of the host, or
    /// nothing to show and everything it started gone back.
    pub(crate) fn quick_open(&mut self, Open { anchor, input, focus, sinks, headset, room }: Open) -> Out {
        let built = quick_build(self, focus, sinks, headset, room);
        let Some((q, rows, what)) = built else {
            log("quick: nothing to show");
            return self.quick_closed();
        };
        let (columns, height) = rows.cells();
        self.quick.opening = Some((input == Input::Keys, what));
        let ask = PopupAsk::new(PopupKind::Module(ModulePopup::Quick), anchor, (columns, height), input, PopupBody::Quick(Box::new(q)));
        self.popup.host_mut().ask_open(OpenAsk::Popup(ask.painted(rows)));
        Out::Nothing
    }

    /// `alpheus-launch --quick [sound]`, answered before the launcher's guard
    /// (`shell/socket/glue/mod.rs`, `watch_connection`): toggles the panel on the focused output, the keyboard without a grab;
    /// a verb within TOGGLE_DEBOUNCE of the verb's own open is ignored. Done, also
    /// without the module (nothing opens); what the panel asks of the others goes to `map_quick`.
    pub(crate) fn quick_verb(&mut self, request: &Request) -> Reply {
        let Request::Quick(verb) = request else { return Reply::Done };
        if !self.quick_enabled() {
            log("quick: asked, but the quick module is not in modules");
            return Reply::Done;
        }
        if self.popup.quick().is_some() && verb_debounced(self.quick.verb_opened, Instant::now()) {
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
        let out = self.quick_toggle(None, focus);
        self.map_quick(out);
        Reply::Done
    }

    /// `f` on the open panel and what it reads; Nothing when the panel is not open.
    pub(crate) fn quick_with(&mut self, f: impl FnOnce(&mut Quick, &Live) -> QuickAction) -> QuickAction {
        // Taking these fields out of `self` at once lets the borrow checker see that the popup (changed
        // by `f`) and the bar and do-not-disturb state (only read to build `live`) are different things.
        let App { popup, bar, dnd, auto, .. } = self;
        let live = panel_live(bar, &dnd.model(), auto);
        match popup.body_mut() {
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
    /// hand-off to the Bluetooth wiring; the asks of do-not-disturb and Shield come back as an `Out`
    /// (the root maps it). The one place an action is done.
    pub(crate) fn quick_action(&mut self, action: QuickAction) -> Out {
        match action {
            QuickAction::Nothing => {}
            QuickAction::Redraw => self.quick_refresh(),
            QuickAction::Close => self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::Escape),
            QuickAction::Run { argv, what } => run_each(self, &[(argv, what)]),
            QuickAction::RunEach(each) => run_each(self, &each),
            QuickAction::PortalLogin => crate::features::portal::login(self),
            QuickAction::NightLight => crate::features::auto::night_toggle_now(self),
            QuickAction::Center(ask) => self.quick_center(ask),
            QuickAction::RunAndClose { argv, what } => {
                start(self, How::Scoped, &argv, &what);
                self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::Activated);
            }
            QuickAction::RunSecret { argv, what } => {
                // The open password field handed to nmcli (`quick_spawn_secret`), then the panel repainted.
                let App { popup, exec, .. } = &mut *self;
                if let Some(PopupBody::Quick(q)) = popup.body_mut()
                    && let Some(line) = quick_spawn_secret(exec.as_ref(), q, &argv, &what)
                {
                    log(&line);
                }
                self.quick_refresh();
            }
            // The acting connection (bt_app.rs), opened for a call when BlueZ has an adapter.
            QuickAction::Bluetooth(orders) => {
                self.bt_run(orders);
                self.quick_refresh();
            }
            // The one path (`notify/app.rs`): persisted, given to the server; it repaints this panel.
            QuickAction::ToggleDnd => return Out::ToggleDnd,
            // Shield mode (shield/app/mod.rs): a switch repaints through its publish (the row says `…`); an
            // allow or a refusal changes only the panel's own state, repainted by the root: one paint either way.
            QuickAction::Shield(ask) => return Out::Shield(ask, self.bar.shield),
            QuickAction::ChargeLimit(full) => {
                if self.battery.ask_charge_limit(full) {
                    log("quick: charge limit asked");
                }
            }
            // The detail's choice, as the CLI would send it (`notify/app.rs`).
            QuickAction::Dnd(c) => {
                let until = self.bar.config.quick.dnd_until_hm();
                match dnd_request(c, until, alpheus_common::local_time::unix_secs() as i64) {
                    Some(r) => match self.map_notify(notify_verb(&r, &self.bar.config, alpheus_common::local_time::unix_secs())) {
                        Reply::Error(m) => log(&format!("quick: do not disturb refused ({m})")),
                        _ => log(&format!("quick: do not disturb {}", dnd_word(c, until))),
                    },
                    None => log("quick: do not disturb refused (no such local time)"),
                }
                self.quick_refresh();
            }
        }
        Out::Nothing
    }

    /// Spawns `argv` through the daemon's executor, never waiting: `spawn_logged`.
    pub(crate) fn quick_spawn(&mut self, argv: &[String], what: &str) {
        start(self, How::Bare, argv, what);
    }

    /// After anything that may change what the panel shows (a key, a press, a sound or profile
    /// message, a do-not-disturb change, a re-read): fitted, rebuilt and painted (`Popups::draw`
    /// commits nothing when the rows did not change), the timer re-synced. Nothing left to show:
    /// the panel closes. The read of the blocked devices the panel then wants is asked of Shield by
    /// `map_quick` (`Out::refresh`); a repaint that cannot start one calls this alone.
    pub(crate) fn quick_refresh(&mut self) {
        if !self.popup.quick().is_some() {
            return;
        }
        let rows = {
            let App { popup, bar, dnd, auto, .. } = &mut *self;
            let live = panel_live(bar, &dnd.model(), auto);
            match popup.body_mut() {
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
            Some(r) => self.popup.host_mut().repaint(PopupKind::QUICK, r),
            None => self.popup.host_mut().close_popup(PopupKind::QUICK, PopupClose::ItemGone),
        }
        self.quick.timer_sync(&self.popup, self.loop_handle.as_ref());
        self.quick.wifi_sync(&self.popup);
        self.quick_bt_sync();
        self.quick.vpn_sync(&self.popup);
    }

    /// The follower's `outcome` (`followed`), logged; the tap and the timer then
    /// follow it: re-armed on its deadline while it waits (it may move to ACTIVATION_BOUND), both
    /// let go once it ended.
    fn quick_follow(&mut self, outcome: Outcome) {
        let App { exec, quick, .. } = self;
        for line in followed(exec.as_ref(), &mut quick.wifi_follow, outcome) {
            log(&line);
        }
        self.quick.wifi_sync(&self.popup);
        self.quick.timer_sync(&self.popup, self.loop_handle.as_ref());
    }

    /// The timer fired (calloop callback; its source is dropped): the slider levels that waited
    /// for their window sent, the due re-reads, then a refresh.
    pub(crate) fn quick_tick(app: &mut App, now: Instant) {
        app.quick.timer.fired();
        let (mut due, device, kbd) = match app.popup.body_mut() {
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
        for (what, why) in [("wifi", &due.wifi_failed), ("vpn", &due.vpn_failed)] {
            why.iter().for_each(|why| log(&format!("quick: {what} connection failed ({why})")));
        }
        // A Bluetooth call's deadline: its pairing cancelled, its answer forgotten, `failed`.
        for line in &due.bt_logs {
            log(line);
        }
        app.bt_run(std::mem::take(&mut due.bt_orders));
        for a in &due.run {
            let QuickAction::Run { argv, what } = a else {
                let out = app.quick_action(a.clone());
                app.map_quick(out);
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
        let kbd_level = due.kbd.then(|| kbd.as_deref().map_or(KbdReread::Gone, |d| kbd_backlight::reread::reread(kbd_dir, d)));
        let airplane = due.airplane.then(|| airplane_at_open(&app.bar.config.quick));
        // One entry per toggle: Some(its state, read now) when its re-read is due, else None.
        let states = Toggle::ALL.map(|t| due.toggles[t.index()].then(|| toggle_state(&app.bar.config.quick, t)));
        if due.shield_failed {
            app.map_quick(Out::FailedDue);
        }
        if let Some(PopupBody::Quick(q)) = app.popup.body_mut() {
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
        let (leaving, waiting, follow) = match self.popup.body_mut() {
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
    pub(crate) fn quick_closed(&mut self) -> Out {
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
        self.quick.bt_close(self.loop_handle.as_ref());
        // Nothing of the VPNs outlives the panel either (no follower: its attempt goes with it).
        if let Some(tap) = &self.quick.vpn_tap {
            tap.set(VpnScope::Closed);
        }
        let at = self.quick.wifi_follow.as_ref().map(WifiFollow::deadline);
        self.quick.timer.sync_opt(self.loop_handle.as_ref(), at, App::quick_tick);
        // Nothing of the blocked devices outlives the panel: the root has Shield forget its listing.
        Out::Forget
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
        if let Some(PopupBody::Quick(q)) = self.popup.body_mut() {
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
        self.quick.vpn_sync(&self.popup);
        self.popup.quick().is_some()
            && matches!(m, Msg::Sound(_) | Msg::Profile(_) | Msg::Wifi { .. } | Msg::Bluetooth(_) | Msg::Bt { .. } | Msg::Vpn { .. })
    }
}

/// A Wi-Fi state taken from the bar: to the open panel, or to a followed attempt.
fn quick_take_wifi(app: &mut App, open: Option<u64>, state: Option<WifiState>) {
    let now = Instant::now();
    let current = app.quick.wifi_tap.as_ref().map(|t| t.snapshot().1);
    let App { popup, bar, dnd, quick, auto, .. } = &mut *app;
    let news = match popup.body_mut() {
        Some(PopupBody::Quick(q)) => panel_wifi(q, &panel_live(bar, &dnd.model(), auto), open, state, current, now),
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
        if let Some(why) = news.failed() {
            log(&format!("quick: wifi connection failed ({why})"));
        }
        let out = app.quick_action(news.into_action());
        app.map_quick(out);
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
    let App { popup, bar, dnd, auto, .. } = &mut *app;
    let action = match popup.body_mut() {
        Some(PopupBody::Quick(q)) => panel_bt(q, &panel_live(bar, &dnd.model(), auto), open, view, current, now),
        _ => None,
    };
    if let Some(action) = action {
        let out = app.quick_action(action);
        app.map_quick(out);
    }
}

/// A VPN state taken from the bar: to the open panel only, dropped with none.
fn quick_take_vpn(app: &mut App, open: Option<u64>, state: Option<VpnState>) {
    let now = Instant::now();
    let current = app.quick.vpn_tap.as_ref().map(|t| t.snapshot().1);
    let App { popup, bar, dnd, auto, .. } = &mut *app;
    let news = match popup.body_mut() {
        Some(PopupBody::Quick(q)) => panel_vpn(q, &panel_live(bar, &dnd.model(), auto), open, state, current, now),
        _ => None,
    };
    if let Some(news) = news {
        if let Some(why) = news.failed() {
            log(&format!("quick: vpn connection failed ({why})"));
        }
        let out = app.quick_action(news.into_action());
        app.map_quick(out);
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
) -> Option<(Quick, alpheus_bar::widgets::boxed::Boxed, String)> {
    let backlight = backlight_at_open(&app.bar.config.osd);
    let toggles = [toggle_state(&app.bar.config.quick, Toggle::KeepAwake), toggle_state(&app.bar.config.quick, Toggle::NightLight)];
    let live = panel_live(&app.bar, &app.dnd.model(), &app.auto);
    let mut q = Quick::new(focus, &live, sinks, backlight, toggles, room);
    q.set_headset(headset);
    q.set_kbd(kbd_at_open(&app.bar.config.quick));
    q.set_airplane(airplane_at_open(&app.bar.config.quick));
    // The one stat of the open: the Wi-Fi QR program beside the daemon.
    q.wifi.share = alpheus_common::radios::quick_argv::qr_program(std::env::current_exe(), Path::is_file);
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
