//! The battery's wiring on the daemon: feeds the alerts from the power readings and hands an alert
//! to the notification server.
//!
//! Never: give an alert while the server does not hold the name; start a thread or run a command; panic.
//! See: docs/features/notifications.md, docs/decisions.md ("A battery alert is given only while the server serves")

use crate::config::BarConfig;
use crate::features::battery::Battery;
use crate::features::battery::alert::{Alert, BatteryAlerts, alert_notification, alerts_wanted};
use crate::features::battery::charge::tap_for;
use crate::log::write as log;
use crate::session_bus::notifications::minute_now;
use crate::sources::dbus::ChargeTap;
use crate::state::Msg;
use crate::wayland::App;
use alpheus_common::launcher_ipc::{NOT_YET, Reply, Request};
use std::sync::Arc;
use std::time::Instant;

/// What the battery keeps on the daemon: the low-battery alerts and the charge limit's tap.
pub(crate) struct BatteryApp {
    /// Only with the battery and notifications modules and a threshold in `[battery] warn`.
    alerts: Option<BatteryAlerts>,
    /// Shared with the D-Bus thread. Only with `[battery] charge_limit = true` and the quick panel.
    charge_tap: Option<Arc<ChargeTap>>,
}

impl BatteryApp {
    /// The alerts, when wanted; the tap is made later, before the D-Bus thread starts.
    pub(crate) fn new(config: &BarConfig) -> BatteryApp {
        let alerts = alerts_wanted(&config.modules, &config.battery.warn).then(|| BatteryAlerts::new(&config.battery.warn));
        BatteryApp { alerts, charge_tap: None }
    }

    /// The keeper's tap (`tap_for`): only with the key on `true` and the quick panel on.
    pub(crate) fn make_tap(&mut self, key: Option<bool>, quick: bool) {
        self.charge_tap = tap_for(key, quick);
    }

    pub(crate) fn tap(&self) -> Option<Arc<ChargeTap>> {
        self.charge_tap.clone()
    }

    /// A reading (None: the last one again). `serving`: someone can show an alert.
    pub(crate) fn alert(&mut self, reading: Option<Option<Battery>>, serving: bool) -> Option<Alert> {
        let alerts = self.alerts.as_mut()?;
        // No new reading (the outer None): the last one again.
        let laptop = reading.unwrap_or_else(|| alerts.last());
        alerts.feed(laptop, serving)
    }

    /// The battery detail's button: the keeper's tap hears `full`. Whether the ask was passed on
    /// (false: no tap, the key is not `true`).
    pub(crate) fn ask_charge_limit(&self, full: bool) -> bool {
        self.charge_tap.as_deref().inspect(|t| t.ask(full)).is_some()
    }
}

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
        let Some(alert) = self.battery.alert(reading, serving) else { return };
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

/// `battery` and `battery full|keep` (`features/launcher/socket_glue.rs`).
// The feature does not read its state yet: `not yet` until it does.
pub(crate) fn battery_request(_app: &mut App, _request: &Request) -> Reply {
    Reply::Error(NOT_YET.into())
}

#[cfg(test)]
mod tests;
