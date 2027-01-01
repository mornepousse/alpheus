//! Low-battery alerts, pure: one alert per threshold crossed while discharging.
//! The laptop's percentage is set against `[battery] warn`; any charge re-arms the alerts.
//!
//! Never: read a clock or a setting or start anything; count an alert as given while nobody can show
//! it (`feed` takes `serving`, an alert held back stays armed); panic.
//! See: docs/features/notifications.md, docs/decisions.md ("A battery alert is given only while the server serves")

use crate::battery::alert::Alert;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_sources::session::clamp::action;
use alpheus_vocab::notify::incoming::BATTERY_TAG;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;

/// The thresholds and what has been alerted since the last charge.
pub struct BatteryAlerts {
    /// Descending, so the last one is the lowest.
    thresholds: Vec<u8>,
    /// The lowest threshold alerted since the last charge.
    fired: Option<u8>,
    /// The latest reading, so an alert held back while the server was not serving can go out
    /// when it starts (`last`).
    last: Option<Battery>,
}

impl BatteryAlerts {
    /// `warn` is `[battery] warn`, in any order and with repeats.
    pub fn new(warn: &[u8]) -> BatteryAlerts {
        let mut thresholds = warn.to_vec();
        thresholds.sort_unstable_by(|a, b| b.cmp(a));
        thresholds.dedup();
        BatteryAlerts { thresholds, fired: None, last: None }
    }

    /// The latest reading seen.
    pub fn last(&self) -> Option<Battery> {
        self.last
    }

    /// A reading of the laptop's battery. Discharging: the lowest threshold at or above the
    /// percentage and below the last one alerted gives the alert (a jump past two gives one).
    /// The alert counts as given only when `serving` (someone can show it): otherwise the state
    /// stays armed and `last` re-offers it later. Any charge re-arms; an unknown state or no
    /// battery changes nothing.
    pub fn feed(&mut self, laptop: Option<Battery>, serving: bool) -> Option<Alert> {
        let b = laptop?;
        self.last = Some(b);
        match b.charge {
            Charge::Charging | Charge::Full | Charge::PendingCharge => {
                self.fired = None;
                None
            }
            Charge::Unknown => None,
            Charge::Discharging => {
                // Only a threshold below the last one alerted can alert: a reading that wobbles
                // around one never repeats it.
                let below = self.fired.unwrap_or(u8::MAX);
                // `?` ends the function with None when no threshold is crossed.
                let t = self.thresholds.iter().copied().filter(|&t| b.percent <= t && t < below).min()?;
                if !serving {
                    return None;
                }
                self.fired = Some(t);
                Some(Alert::new(t, b.percent, self.thresholds.last() == Some(&t)))
            }
        }
    }
}

/// The notification an alert becomes: category `device.warning`; only the critical alert is
/// sticky (urgency critical, so no expiry), the others take the server's default timeout. Its
/// `default` action, a click, opens the Power tab (`bubbles::click_action`).
pub fn alert_notification(a: Alert) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary: if a.critical() { "Battery critical" } else { "Battery low" }.into(),
        body: format!("{} % left", a.percent()),
        actions: action("default", "Open").into_iter().collect(),
        urgency: if a.critical() { Urgency::Critical } else { Urgency::Normal },
        expire_ms: -1,
        desktop_entry: None,
        category: Some("device.warning".into()),
        transient: false,
        resident: false,
        tag: Some(BATTERY_TAG.into()),
        value: None,
    }
}

/// Alerts run with both the battery and the notifications modules, and a threshold to watch.
pub fn alerts_wanted(modules: &[ModuleId], warn: &[u8]) -> bool {
    modules.contains(&ModuleId::Battery) && modules.contains(&ModuleId::Notifications) && !warn.is_empty()
}
