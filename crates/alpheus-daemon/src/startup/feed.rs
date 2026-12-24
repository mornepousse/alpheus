//! The flags that keep the bar to one redraw per loop pass: a message only raises one, and
//! `after_dispatch` draws.
//!
//! See: docs/tour.md.

use super::*;

/// Applies a message to the bar. Any compositor event, or a resources tick, also refreshes the
/// clock: coming out of sleep, the timer (a monotonic clock, stopped during sleep) can lag by a
/// minute; the first focus change puts the clock right again — and so does the next resources
/// reading, which needs no interaction with the compositor at all, so the clock cannot stay stale
/// for up to a minute after a resume in which nothing compositor-related happens.
///
/// This is the cheapest correct option: the resources module, when shown, already ticks on a timer
/// of its own, so the clock rides a wake-up that exists anyway rather than a new one (the
/// alternative was a wake flag threaded through the D-Bus session and publish plumbing, from
/// `PrepareForSleep(false)` into every call site and test there).
pub fn dispatch_msg(bar: &mut Bar, m: Msg, now: impl Fn() -> LocalTime) -> bool {
    let refreshes_clock = matches!(m, Msg::Compositor(_) | Msg::Resources(_));
    let mut changed = bar.apply(m);
    if refreshes_clock {
        changed |= bar.apply(Msg::Clock(now()));
    }
    changed
}

/// What the loop needs to redraw at most once per pass through
/// `loop.dispatch()`, even if a burst of events (e.g. niri, which sends
/// several lines at once) triggers several callbacks there (channel, clock):
/// each one calls `on_message`, which updates the bar and raises the
/// `dirty` flag WITHOUT ever drawing; `after_dispatch`, called once after
/// `dispatch()` returns, draws if needed and lowers the flag. `App`
/// (wayland/mod.rs) implements it for real; the tests implement it on a plain
/// counter, with no Wayland connection.
pub trait DeferredRedraw {
    fn bar_mut(&mut self) -> &mut Bar;
    fn dirty_mut(&mut self) -> &mut bool;
    fn redraw_now(&mut self);
    /// The OSD's pill drawn if its row changed during the pass (`osd_sound` only updates the
    /// model and the row): a burst of sound messages paints it once.
    fn flush_osd(&mut self);
}

/// Called by every callback (channel message, clock tick): never a redraw
/// here, only the flag.
pub fn on_message(target: &mut impl DeferredRedraw, m: Msg, now: impl Fn() -> LocalTime) {
    if dispatch_msg(target.bar_mut(), m, now) {
        *target.dirty_mut() = true;
    }
}

/// Called exactly once after `loop.dispatch()` returns: redraws if the flag
/// was raised by the burst just processed, and clears it in every case; then
/// the OSD's pill, if its row changed.
pub fn after_dispatch(target: &mut impl DeferredRedraw) {
    if std::mem::take(target.dirty_mut()) {
        target.redraw_now();
    }
    target.flush_osd();
}

/// Mirrors `DeferredRedraw` for the launcher's windows:
/// `Launcher::set_windows` rebuilds the ranker's per-window facts
/// and refilters, so it is not free — a burst of several `Msg::Compositor`
/// messages in the same `dispatch()` pass (niri can send several at once)
/// must feed an open launcher at most once, not once per message.
pub trait WindowsFeed {
    fn windows_dirty_mut(&mut self) -> &mut bool;
    fn feed_windows_now(&mut self);
}

/// Called by the mail callback on every `Msg::Compositor`: only raises the
/// flag, never feeds right away.
pub fn note_compositor_message(target: &mut impl WindowsFeed, m: &Msg) {
    if matches!(m, Msg::Compositor(_)) {
        *target.windows_dirty_mut() = true;
    }
}

/// Called once after `loop.dispatch()` returns (alongside `after_dispatch`):
/// feeds the launcher's windows if the flag was raised by the batch just
/// processed, and lowers it in every case.
pub fn after_dispatch_windows(target: &mut impl WindowsFeed) {
    if std::mem::take(target.windows_dirty_mut()) {
        target.feed_windows_now();
    }
}

/// The bar's messages for a published state, then the uplink's when it was read; None (the whole bus
/// down): "–" for every module, no power profile, no Wi-Fi, no VPN, no failed-units count, no uplink.
pub fn messages(s: Option<alpheus_sources_dbus::session::system_state::SystemState>) -> impl Iterator<Item = Msg> {
    let (all, uplink) = match s {
        Some(s) => (
            [
                Msg::Network(s.network),
                Msg::Bluetooth(s.bluetooth),
                // The keeper's one-shot flag rides with the battery: the read never sets it.
                Msg::Battery(s.battery.map(|mut b| {
                    if let Some(l) = b.limit.as_mut() {
                        l.one_shot = s.charge_one_shot;
                    }
                    b
                })),
                Msg::Profile(s.power),
                Msg::Wifi { open: Some(s.wifi_open), state: s.wifi },
                Msg::Bt { open: Some(s.bt_open), state: s.bt },
                Msg::Vpn { open: Some(s.vpn_open), state: s.vpn },
                Msg::Units(s.units),
            ],
            // Last, and only when read (`[auto] shield`): no key, no message.
            s.uplink.map(Msg::Uplink),
        ),
        None => (
            [
                Msg::Network(None),
                Msg::Bluetooth(None),
                Msg::Battery(None),
                Msg::Profile(None),
                Msg::Wifi { open: None, state: None },
                Msg::Bt { open: None, state: None },
                Msg::Vpn { open: None, state: None },
                Msg::Units(None),
            ],
            None,
        ),
    };
    all.into_iter().chain(uplink)
}
