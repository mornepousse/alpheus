//! The battery's wiring on the daemon: power readings in, alerts out to the notification server.
//!
//! It feeds the alerts from the power readings and hands an alert to the server.
//!
//! Never: give an alert while the server does not hold the name; start a thread or run a command; panic.
//! See: docs/features/notifications.md, docs/decisions.md ("A battery alert is given only while the server serves")

use crate::wayland::App;
use alpheus_bar::state::feed::Feed;
use alpheus_base::log::write as log;
use alpheus_common::launcher_ipc::limits::NOT_YET;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::wire::battery::{BatteryBody, encode};
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_quick::details::battery_body;
use alpheus_sources_dbus::battery::charge::tap_for;
use alpheus_sources_dbus::session::taps::charge_tap::ChargeTap;
use alpheus_status::battery::alert::Alert;
use alpheus_status::battery::battery_alerts::{BatteryAlerts, alert_notification, alerts_wanted};
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::power_state::PowerState;
use std::sync::Arc;

/// What a reading asks of the root.
#[must_use]
pub(crate) enum Out {
    Nothing,
    /// An alert to give through the notification service.
    Notice(Box<Incoming>),
}

/// What the battery keeps on the daemon: the low-battery alerts and the charge limit's tap.
pub(crate) struct BatteryApp {
    /// Only with the battery and notifications modules and a threshold in `[battery] warn`.
    alerts: Option<BatteryAlerts>,
    /// Shared with the D-Bus thread. Only with `[battery] charge_limit = true` and the quick panel.
    charge_tap: Option<Arc<ChargeTap>>,
}

const NOT_ASKED: &str = "the charge limit is not asked here: charge_limit is not true in [battery]";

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

    /// A reading (None: the last one again): what the root must do. `serving`: someone can show an alert.
    pub(crate) fn on_reading(&mut self, reading: Option<Option<Battery>>, serving: bool) -> Out {
        let Some(alert) = self.alert(reading, serving) else { return Out::Nothing };
        log(&format!("battery: alert at {} %", alert.threshold()));
        // Boxed: the notice is moved to the root's match by pointer; it was heap-allocated before.
        Out::Notice(Box::new(alert_notification(alert)))
    }

    pub(super) fn alert(&mut self, reading: Option<Option<Battery>>, serving: bool) -> Option<Alert> {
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

/// `battery` and `battery full|keep` (`shell/socket/glue/mod.rs`): the last reading from memory,
/// and the button's ask under the panel's own conditions.
pub(crate) fn battery_request(app: &App, request: &Request) -> Reply {
    let power = match &app.bar.battery {
        Feed::Ready(p) => Some(p),
        _ => None,
    };
    answer(&app.battery, power, app.bar.config.battery.charge_limit, request)
}

pub(super) fn answer(battery: &BatteryApp, power: Option<&PowerState>, key: Option<bool>, request: &Request) -> Reply {
    match request {
        Request::Battery => Reply::Battery(encode(&battery_body(power, key))),
        Request::BatteryAsk(full) => match refusal(power, key, *full) {
            Some(why) => Reply::Error(why.into()),
            // No tap: the quick panel is off, so no keeper listens.
            None if battery.ask_charge_limit(*full) => Reply::Done,
            None => Reply::Error(NOT_ASKED.into()),
        },
        _ => Reply::Error(NOT_YET.into()),
    }
}

/// Why the panel's button would not be there for this ask, in its own terms; None: ask the keeper.
fn refusal(power: Option<&PowerState>, key: Option<bool>, full: bool) -> Option<&'static str> {
    if key != Some(true) {
        return Some(NOT_ASKED);
    }
    let BatteryBody::On(b) = battery_body(power, key) else { return Some("no battery takes a charge limit") };
    if !full {
        return (!b.one_shot).then_some("the limit is already kept");
    }
    if b.one_shot {
        return Some("already charging to 100 %");
    }
    // Not `can_one_shot` alone: it also needs a limit set, whose words differ from the mains'.
    if b.on_mains != Some(true) {
        return Some("not on mains");
    }
    (!b.can_one_shot).then_some("no charge limit is set")
}
