//! The order a `Mail::Bar` message reaches the features: one constant, one test.
//!
//! The test is `feed_order_is_the_documented_order`.
//!
//! Never: reorder `FEED_ORDER` without writing why, or call a feeder in the middle of
//! `on_bar_message`: a new feature adds a variant and a row here. One feeder's panic loses that
//! feeder's reading of the message, never the others' nor the bar's.
//!
//! See: docs/ARCHITECTURE.md ("The feed orders", I8), docs/decisions.md ("The feed order is one
//! constant").

use crate::features::battery::Out;
use crate::features::notify::{NoticeOwner, Posting, serving};
use crate::shell::guard::guarded;
use crate::startup::feed::on_message;
use crate::startup::windows_feed::note_compositor_message;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::sys::clock::LocalTime;
use alpheus_notify::notify::CloseReason;
use alpheus_notify::portal::{Order as PortalOrder, bubble};
use std::time::Instant;

/// One reader of a bar message. The order is `FEED_ORDER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Feeder {
    /// Takes a sound message's sink list, a Wi-Fi, Bluetooth or VPN state for the open panel.
    Quick,
    Osd,
    Hooks,
    Privacy,
    Battery,
    Auto,
    Portal,
    /// Raises the launcher's windows flag on a compositor message.
    Compositor,
    /// The bar's own handling: it keeps the message.
    Bar,
    /// The failed-units notice: the user manager's read and the system count's settle.
    Failed,
}

/// The order of the readers of one bar message. Each position says why it is there, or says it is
/// kept as found.
///
/// - `Quick` first: it takes a sound message's sink list (and the Wi-Fi, Bluetooth and VPN states)
///   out of the message, so the bar never keeps them and no later reader sees them.
/// - `Osd` before the bar keeps the message: its trigger rules compare it with the last one (a
///   sound message, and a passive kind's), so the bar's copy must still be the previous one.
/// - `Hooks` before `Privacy`: a sound or compositor source going down must be known when the
///   privacy indicators it clears reach `hooks_capture`.
/// - `Privacy` after the hooks: it reads sound and compositor messages.
/// - `Battery`, `Auto`, `Portal`, `Compositor`: order kept as found, reason not recorded.
/// - `Bar` after the feeders: they read the message before the bar keeps it.
/// - `Failed` after the bar: it settles the system count once the bar applied `Msg::Units`. (Its
///   user manager read for `Msg::UnitsRead` used to run before the bar; the bar does nothing with
///   that message, so the read moved with it.)
///
/// After the last feeder, the quick panel is refreshed if `Quick` took something.
pub(crate) const FEED_ORDER: [Feeder; 10] = [
    Feeder::Quick,
    Feeder::Osd,
    Feeder::Hooks,
    Feeder::Privacy,
    Feeder::Battery,
    Feeder::Auto,
    Feeder::Portal,
    Feeder::Compositor,
    Feeder::Bar,
    Feeder::Failed,
];

/// One message on its way through the feeders: the message until the bar keeps it, and what the
/// early feeders left for the late ones.
struct Pass {
    msg: Option<Msg>,
    /// The quick panel shows what the message carried: refreshed once the bar has it.
    quick: bool,
    /// The system count arrived (`Msg::Units`).
    units: bool,
    /// The system count was read (`Msg::UnitsRead`).
    read: bool,
}

/// Runs `each` on every feeder of `order`, in order, each under its own panic guard: a panic skips
/// that feeder only.
fn through(order: &[Feeder], mut each: impl FnMut(Feeder)) {
    for feeder in order {
        guarded("bar feed", || each(*feeder));
    }
}

impl App {
    /// One message from a source thread, told to the features in the order of `FEED_ORDER`: each
    /// feeder's arm calls the feature, which answers, and the root maps the answer. The panel is
    /// refreshed afterwards if the quick panel took something.
    pub(crate) fn on_bar_message(&mut self, m: Msg) {
        let mut pass = Pass { read: matches!(m, Msg::UnitsRead), units: matches!(m, Msg::Units(_)), quick: false, msg: Some(m) };
        through(&FEED_ORDER, |feeder| {
            match (feeder, pass.msg.as_mut()) {
                (Feeder::Quick, Some(m)) => pass.quick = self.quick_take(m),
                (Feeder::Osd, Some(m)) => {
                    let out = self.osd.heard(m, &self.bar.config, Instant::now());
                    self.map_osd(out);
                }
                (Feeder::Hooks, Some(m)) => self.hooks.iter_mut().for_each(|h| h.on_message(m, &*self.exec)),
                // A change redraws the bar and follows the popup; none still moves the off-delay's timer.
                (Feeder::Privacy, Some(m)) => match self.privacy.feed(m, &self.bar.config, Instant::now()) {
                    true => {
                        let out = self.privacy.publish(&mut self.bar.privacy, self.popup.privacy_shown());
                        self.map_privacy(out);
                    }
                    false => self.privacy_timer_sync(),
                },
                // A power reading: the laptop's battery against `[battery] warn`; an alert goes through the service.
                (Feeder::Battery, Some(Msg::Battery(Some(state)))) => {
                    let serving = serving(self.notifications());
                    if let Out::Notice(n) = self.battery.on_reading(Some(state.laptop), serving) {
                        self.bus.post(*n, Posting::PLAIN);
                    }
                }
                (Feeder::Auto, Some(m)) => {
                    let shield = self.shield.as_ref().and_then(|s| s.model.state());
                    let bus = &self.bus;
                    let orders = self.auto.on_message(m, &self.bar.config, shield, |read| bus.read_players(read));
                    self.map_auto(orders);
                }
                (Feeder::Portal, Some(m)) => self.portal_feed(m),
                (Feeder::Compositor, Some(m)) => note_compositor_message(self, m),
                (Feeder::Bar, _) => pass.msg.take().into_iter().for_each(|m| on_message(self, m, || LocalTime::now().0)),
                (Feeder::Failed, _) => self.failed_after_bar(pass.read, pass.units),
                _ => {}
            }
        });
        if pass.quick {
            self.quick_refresh();
        }
    }

    /// A message of the bar, before the bar keeps it: the portal machine's orders, mapped here. Also
    /// the notification server taking its name (`notify_view`), which the portal reads as a message.
    pub(crate) fn portal_feed(&mut self, m: &Msg) {
        let serving = serving(self.notifications());
        for order in self.portal.feed(m, serving) {
            match order {
                // 0: a rule dropped the bubble, nothing is kept.
                PortalOrder::Bubble { wifi } => {
                    let id = self.bus.post(bubble(wifi), Posting::owned(NoticeOwner::Portal));
                    self.portal.given(id);
                }
                PortalOrder::Close(id) => self.notify_act(|s| s.act(|c| c.close(id, CloseReason::Closed, Instant::now()))),
            }
        }
    }
}

mod outs;
pub(crate) mod shield;

#[cfg(test)]
mod tests;
