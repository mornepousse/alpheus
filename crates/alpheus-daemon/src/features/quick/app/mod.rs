//! The quick settings panel's wiring: it opens the panel and feeds it what the daemon knows.
//!
//! It also carries out what the panel asks.
//!
//! Never: put the Wi-Fi password in a command's arguments or format it with `Debug`, put a VPN profile
//!   in a log line, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("A Wi-Fi attempt on a new network outlives
//!   the quick panel")

mod act;
mod center;
mod open;
mod wifi_follow;
use wifi_follow::{WifiFollow, resumed, wifi_scope};
pub(super) mod out;
use out::Out;

use crate::features::quick::{self};
use crate::shell::host::refusal::Refusal;
use crate::shell::host::types::Asked;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popups::Popups;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_common::radios::rfkill::{self, airplane::Airplane};
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_config::panels::toggle::Toggle;
use alpheus_quick::panel::live::Live;
use alpheus_quick::panel::quick::Quick;
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_quick::panel::taken::{
    bluez_left, open_current, panel_bt, panel_vpn, panel_wifi, taken_bt, taken_headset, taken_sinks, taken_vpn, taken_wifi,
};
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources_dbus::nm::wifi::wifi_tap::WifiTap;
use alpheus_surface::deadline::DeadlineTimer;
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
    let news = if let Some(PopupBody::Quick(q)) = popup.body_mut() {
        panel_wifi(q, &panel_live(bar, &dnd.model(), auto), open, state, current, now)
    } else {
        // The follower's open is the one the tap still has (it never went Closed).
        if open_current(open, current)
            && let Some(outcome) = quick.wifi_follow.as_mut().map(|f| f.set_state(state))
        {
            app.quick_follow(outcome);
        }
        None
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

#[cfg(test)]
mod tests;
