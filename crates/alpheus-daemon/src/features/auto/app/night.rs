//! The night light's wiring: the schedule's glue to the clock, the gamma controls and one deadline.
//!
//! `NightPlan` is the pure half (what to apply and when to look again, from a `LocalMinute` and an
//! instant given to it); `NightApp` holds it with the gamma and the timer, and exists only with
//! `[auto] night_light` and a compositor that offers the gamma global.
//!
//! The deadline is monotonic, so a laptop asleep across a dusk fires it late: the clock's minute tick
//! calls `night_check` as well, and a check applies what the schedule gives now, never what the
//! deadline meant (`a_late_deadline_is_caught_up_by_the_minute_tick`).
//!
//! Never: arm a timer by day with nothing to change; hold a deadline for a moment already past;
//! turn a local minute into a deadline by subtracting local minutes (`LocalMinute::instant`).
//! See: docs/features/auto.md

use super::AutoApp;
use crate::clock::{LocalTime, utc_offset_minutes};
use crate::config::BarConfig;
use crate::deadline::DeadlineTimer;
use crate::features::auto::NightLightConfig;
use crate::features::auto::gamma::Gamma;
use crate::features::auto::night::{DAY_KELVIN, LocalMinute, NightLight, NightRow};
use crate::wayland::App;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_output::WlOutput;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What one look at the clock asks: a temperature to put on the outputs, and a deadline to arm.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Check {
    /// Some when the colour in force is not the one last applied.
    pub(super) apply: Option<u16>,
    /// Some when the next change moved: the monotonic moment to look again at.
    pub(super) deadline: Option<Instant>,
}

/// The schedule, what was last applied and which change the deadline stands for.
#[derive(Debug)]
pub(super) struct NightPlan {
    light: NightLight,
    applied: u16,
    /// The change (UTC minute) the armed deadline waits for; a check that finds the same one leaves
    /// the timer alone, so a minute tick never moves it.
    armed: Option<i64>,
}

impl NightPlan {
    pub(super) fn new(cfg: NightLightConfig) -> NightPlan {
        NightPlan { light: NightLight::new(cfg), applied: DAY_KELVIN, armed: None }
    }

    /// The colour in force at `now` (`second` into its minute, `at` on the monotonic clock), and the
    /// deadline of the next change. Cheap and idempotent: the timer and the minute tick both call it.
    pub(super) fn check(&mut self, now: LocalMinute, second: u8, at: Instant) -> Check {
        let kelvin = self.light.at(now);
        let apply = (kelvin != self.applied).then_some(kelvin);
        self.applied = kelvin;
        let target = self.light.next_change(now).map_or(now.instant() + 1, |n| n.instant());
        let deadline = (self.armed != Some(target)).then(|| {
            self.armed = Some(target);
            let secs = ((target - now.instant()) * 60 - i64::from(second)).max(0);
            at + Duration::from_secs(secs as u64)
        });
        Check { apply, deadline }
    }

    /// The deadline fired: the next check arms again, even for the same change.
    fn fired(&mut self) {
        self.armed = None;
    }
}

/// The night light on the daemon: the plan, the gamma controls, the one deadline.
pub(super) struct NightApp {
    plan: NightPlan,
    gamma: Gamma,
    timer: DeadlineTimer,
}

/// Seconds since the epoch now.
fn epoch_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The local minute of an instant, with the offset of its own date.
pub(super) fn local_minute(epoch: i64) -> LocalMinute {
    let t = LocalTime::from_epoch(epoch);
    LocalMinute { date: (t.year, t.month, t.day), minute: u16::from(t.hour) * 60 + u16::from(t.minute), offset: utc_offset_minutes(epoch) }
}

impl AutoApp {
    /// The machines of `config`, with the gamma global bound only when `[auto] night_light` is set: without
    /// the key no manager is bound, no timer is built.
    pub(crate) fn bound(config: &BarConfig, globals: &GlobalList, qh: &QueueHandle<App>) -> AutoApp {
        let mut auto = AutoApp::new(config);
        let Some(cfg) = &config.auto.night_light else { return auto };
        auto.night =
            Gamma::bind(globals, qh).map(|gamma| NightApp { plan: NightPlan::new(cfg.clone()), gamma, timer: DeadlineTimer::new() });
        auto
    }

    /// Looks at the clock: the colour in force goes on the outputs when it changed, and the deadline
    /// follows the next change. The clock's minute tick and the deadline both come here.
    pub(crate) fn night_check(&mut self, epoch: i64, handle: Option<&LoopHandle<'static, App>>, qh: &QueueHandle<App>) {
        let Some(night) = self.night.as_mut() else { return };
        let check = night.plan.check(local_minute(epoch), epoch.rem_euclid(60) as u8, Instant::now());
        if let Some(kelvin) = check.apply {
            night.gamma.apply(kelvin, qh);
        }
        if check.deadline.is_some() {
            night.timer.sync_opt(handle, check.deadline, night_due);
        }
    }

    /// The row or the Tools entry was used: the opposite of what is in force, then a look. With another
    /// gamma client holding an output nothing is done: alpheus never fights it.
    pub(crate) fn night_toggle(&mut self, epoch: i64, handle: Option<&LoopHandle<'static, App>>, qh: &QueueHandle<App>) {
        let Some(night) = self.night.as_mut().filter(|n| !n.gamma.in_use()) else { return };
        night.plan.light.toggle(local_minute(epoch));
        self.night_check(epoch, handle, qh);
    }

    /// What the row says; None without the gamma global (no row at all).
    pub(crate) fn night_row(&self, epoch: i64) -> Option<NightRow> {
        let night = self.night.as_ref()?;
        Some(night.plan.light.row(local_minute(epoch), night.gamma.in_use()))
    }

    /// An output appeared: it gets the colour in force at once.
    pub(crate) fn output_added(&mut self, output: &WlOutput, qh: &QueueHandle<App>) {
        if let Some(night) = self.night.as_mut() {
            night.gamma.output_added(output, qh);
        }
    }

    pub(crate) fn output_removed(&mut self, output: &WlOutput) {
        if let Some(night) = self.night.as_mut() {
            night.gamma.output_removed(output);
        }
    }

    /// The deadline's source is gone (calloop dropped it): the next check arms again.
    fn night_fired(&mut self) {
        if let Some(night) = self.night.as_mut() {
            night.timer.fired();
            night.plan.fired();
        }
    }
}

/// The clock's minute tick, and the deadline's callback: a look with the clock as it is.
pub(crate) fn night_tick(app: &mut App) {
    if app.auto.night.is_none() {
        return;
    }
    let qh = app.qh.clone();
    app.auto.night_check(epoch_now(), app.loop_handle.as_ref(), &qh);
}

/// The row or the Tools entry was used: the native light is toggled, with the clock as it is, and an
/// open quick panel repainted (it says the new state).
pub(crate) fn night_toggle_now(app: &mut App) {
    let qh = app.qh.clone();
    app.auto.night_toggle(epoch_now(), app.loop_handle.as_ref(), &qh);
    app.quick_refresh();
}

/// The native night light's row now; None without the gamma global.
pub(crate) fn night_row_now(auto: &AutoApp) -> Option<NightRow> {
    auto.night_row(epoch_now())
}

/// The deadline fired (its source is dropped, `fired` says so); the check arms the next.
fn night_due(app: &mut App, _: Instant) {
    app.auto.night_fired();
    night_tick(app);
}

#[cfg(test)]
mod tests;
