//! The battery's wiring on the daemon: feeds the alerts from the power readings and hands an alert
//! to the notification server.
//!
//! Never: give an alert while the server does not hold the name; start a thread or run a command; panic.
//! See: docs/features/notifications.md, docs/decisions.md ("A battery alert is given only while the server serves")

use crate::features::battery::{Battery, alert_notification};
use crate::log::write as log;
use crate::session_bus::notifications::minute_now;
use crate::state::Msg;
use crate::wayland::App;
use std::time::Instant;

impl App {
    /// A power reading (before the bar keeps it): the laptop's battery against `[battery] warn`.
    pub(crate) fn battery_feed(&mut self, m: &Msg) {
        if let Msg::Battery(Some(state)) = m {
            self.battery_deliver(Some(state.laptop));
        }
    }

    /// Feeds a reading (None: the last one again, when the server just started serving). An alert
    /// counts as given only while this daemon holds the name; before that it stays armed.
    pub(crate) fn battery_deliver(&mut self, reading: Option<Option<Battery>>) {
        let serving = self.notifications().is_some_and(|n| n.held());
        let Some(alerts) = self.battery_alerts.as_mut() else { return };
        // No new reading (the outer None): the last one again.
        let laptop = reading.unwrap_or_else(|| alerts.last());
        let Some(alert) = alerts.feed(laptop, serving) else { return };
        let n = alert_notification(alert);
        // The closure runs on the notification server (`Notifications`); `act` gives it the model
        // and turns what it answers into signals while the name is held.
        self.notify_act(move |s| {
            s.act(|c| {
                c.notify(n, Instant::now(), minute_now());
                c.take_effects()
            });
        });
        log(&format!("battery: alert at {} %", alert.threshold));
    }
}
