//! The night light's wiring: the schedule's glue to the clock and the gamma controls.
//!
//! `NightPlan` is the pure half (what to apply, from a `LocalMinute` given to it); `NightApp` holds it
//! with the gamma, and exists only with `[auto] night_light` and a compositor that offers the gamma
//! global.
//!
//! No timer of its own: the clock's tick runs whenever the daemon does (one wake-up a minute, a second
//! with a seconds clock, with or without a clock module or a shown bar), and a ramp step is a minute
//! long. A check applies what the schedule gives now, so a laptop asleep across a dusk is caught up
//! by the first tick after it (`a_late_tick_is_caught_up_by_the_next_one`).
//!
//! Never: arm a timer for the light (the tick is the one wake-up); read a minute twice
//! (`a_second_tick_in_the_same_minute_does_not_look_again`).
//! See: docs/features/auto.md

use super::AutoApp;
use crate::features::auto::gamma::Gamma;
use crate::features::auto::night::local_minute::LocalMinute;
use crate::features::auto::night::{DAY_KELVIN, NightLight, NightRow};
use crate::wayland::App;
use alpheus_base::sys::clock::{LocalTime, utc_offset_minutes};
use alpheus_common::launcher_ipc::{NightSet, Reply, Request};
use alpheus_common::wire::night::state::NightState;
use alpheus_common::wire::night::{NightBody, encode};
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::commands::night_light_config::NightLightConfig;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_output::WlOutput;
use smithay_client_toolkit::registry::ProvidesRegistryState;

/// The schedule, what was last applied and the last minute looked at.
#[derive(Debug)]
pub(super) struct NightPlan {
    light: NightLight,
    applied: u16,
    /// The UTC minute last checked: a clock that shows seconds ticks every second, and a minute is
    /// read once. A toggle forgets it.
    checked: Option<i64>,
}

impl NightPlan {
    pub(super) fn new(cfg: NightLightConfig) -> NightPlan {
        NightPlan { light: NightLight::new(cfg), applied: DAY_KELVIN, checked: None }
    }

    /// The colour to put on the outputs when the one in force at `now` is not the one last applied.
    /// Cheap and idempotent: the clock's tick calls it, once a minute or once a second.
    pub(super) fn check(&mut self, now: LocalMinute) -> Option<u16> {
        let minute = now.instant();
        if self.checked == Some(minute) {
            return None;
        }
        self.checked = Some(minute);
        let kelvin = self.light.at(now);
        let apply = (kelvin != self.applied).then_some(kelvin);
        self.applied = kelvin;
        apply
    }

    /// `check` for the instant `epoch`: None while it is the minute already looked at, decided before
    /// the local time is built (a seconds clock would otherwise ask the zone twice a second); else
    /// Some of what `check` says.
    fn check_at(&mut self, epoch: i64) -> Option<Option<u16>> {
        if self.checked == Some(epoch.div_euclid(60)) {
            return None;
        }
        Some(self.check(local_minute(epoch)))
    }

    /// The control center changed the schedule: a new one, with no hold, and the temperature on the
    /// screen kept as the one it goes on from (a ramp in progress is never put back to day).
    fn replace(&mut self, cfg: NightLightConfig) {
        self.light = NightLight::new(cfg);
        self.checked = None;
    }

    /// The row or the Tools entry was used: the opposite of what is in force, looked at again at once.
    fn toggle(&mut self, now: LocalMinute) {
        self.light.toggle(now);
        self.checked = None;
    }

    /// The control center chose `auto`, `on` or `off`: looked at again at once, as a toggle.
    fn set(&mut self, now: LocalMinute, to: NightSet) {
        self.light.set(now, to);
        self.checked = None;
    }
}

/// The night light on the daemon: the plan and the gamma controls.
pub(super) struct NightApp {
    plan: NightPlan,
    gamma: Gamma,
    /// What the plan was made from, to tell a changed key from an unchanged one.
    cfg: NightLightConfig,
}

/// What a new `[auto] night_light` does to the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NightMove {
    Keep,
    /// The key was set: the gamma manager is bound and the machine made.
    Bind,
    /// Another schedule: the machine is replaced, the manager and the controls stay.
    Replace,
    /// The key was unset: every control and the manager are released, the machine dropped.
    Drop,
}

/// From the schedule the machine has (None: no machine) to the one the key says.
pub(crate) fn night_move(have: Option<&NightLightConfig>, want: Option<&NightLightConfig>) -> NightMove {
    match (have, want) {
        (None, None) => NightMove::Keep,
        (None, Some(_)) => NightMove::Bind,
        (Some(_), None) => NightMove::Drop,
        (Some(a), Some(b)) if a == b => NightMove::Keep,
        (Some(_), Some(_)) => NightMove::Replace,
    }
}

/// Seconds since the epoch now.
fn epoch_now() -> i64 {
    alpheus_common::local_time::unix_secs() as i64
}

/// The local minute of an instant, with the offset of its own date.
pub(super) fn local_minute(epoch: i64) -> LocalMinute {
    let t = LocalTime::from_epoch(epoch);
    LocalMinute { date: (t.year, t.month, t.day), minute: u16::from(t.hour) * 60 + u16::from(t.minute), offset: utc_offset_minutes(epoch) }
}

impl AutoApp {
    /// The machines of `config`, with the gamma global bound only when `[auto] night_light` is set: without
    /// the key no manager is bound.
    pub(crate) fn bound(config: &BarConfig, globals: &GlobalList, qh: &QueueHandle<App>) -> AutoApp {
        let mut auto = AutoApp::new(config);
        let Some(cfg) = &config.auto.night_light else { return auto };
        auto.night = Gamma::bind(globals, qh).map(|gamma| NightApp { plan: NightPlan::new(cfg.clone()), gamma, cfg: cfg.clone() });
        auto
    }

    /// What `want` would do to the machine now.
    pub(crate) fn night_move(&self, want: Option<&NightLightConfig>) -> NightMove {
        night_move(self.night.as_ref().map(|n| &n.cfg), want)
    }

    /// `[auto] night_light` changed (the control center): the machine is made with the manager bound,
    /// replaced (the manager and the controls stay), or dropped with every gamma object (`night_move`).
    /// The outputs already there are handed to a new manager; the colour in force goes on at once.
    pub(crate) fn night_sync(
        &mut self,
        want: Option<&NightLightConfig>,
        gamma: Option<Gamma>,
        outputs: &[WlOutput],
        epoch: i64,
        qh: &QueueHandle<App>,
    ) {
        match (self.night_move(want), want) {
            (NightMove::Bind, Some(cfg)) => {
                self.night = gamma.map(|mut gamma| {
                    outputs.iter().for_each(|o| gamma.output_added(o, qh));
                    NightApp { plan: NightPlan::new(cfg.clone()), gamma, cfg: cfg.clone() }
                });
            }
            (NightMove::Replace, Some(cfg)) => {
                if let Some(night) = self.night.as_mut() {
                    night.plan.replace(cfg.clone());
                    night.cfg = cfg.clone();
                }
            }
            (NightMove::Drop, _) => {
                if let Some(night) = self.night.take() {
                    night.gamma.release();
                }
            }
            _ => return,
        }
        self.night_check(epoch, qh);
    }

    /// Looks at the clock: the colour in force goes on the outputs when it changed. The clock's tick
    /// comes here. Says whether a new minute was looked at: only then can the row have changed.
    pub(crate) fn night_check(&mut self, epoch: i64, qh: &QueueHandle<App>) -> bool {
        let Some(night) = self.night.as_mut() else { return false };
        let Some(apply) = night.plan.check_at(epoch) else { return false };
        if let Some(kelvin) = apply {
            night.gamma.apply(kelvin, qh);
        }
        true
    }

    /// The row or the Tools entry was used: the opposite of what is in force, then a look. With every
    /// output refusing gamma (another client holds them) nothing is done: alpheus never fights it.
    pub(crate) fn night_toggle(&mut self, epoch: i64, qh: &QueueHandle<App>) {
        let Some(night) = self.night.as_mut().filter(|n| !n.gamma.in_use()) else { return };
        night.plan.toggle(local_minute(epoch));
        self.night_check(epoch, qh);
    }

    /// The control center chose a state. False when it was not taken: with every output refusing
    /// gamma nothing is done, as for a toggle.
    pub(crate) fn night_set(&mut self, epoch: i64, to: NightSet, qh: &QueueHandle<App>) -> bool {
        let Some(night) = self.night.as_mut().filter(|n| !n.gamma.in_use()) else { return false };
        night.plan.set(local_minute(epoch), to);
        self.night_check(epoch, qh);
        true
    }

    /// Is the native light there (the key is set and the compositor serves the global)? No clock read:
    /// the Tools menu asks it for presence only.
    pub(crate) fn night_present(&self) -> bool {
        self.night.is_some()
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
}

/// A key of `[auto]` changed: the machines follow it (`AutoApp::sync`), the night light is made,
/// replaced or dropped (the gamma manager bound through the app's own registry only when it is
/// made), an open quick panel repainted (its night light row appears or goes).
pub(crate) fn auto_changed(app: &mut App) {
    app.auto.sync(&app.bar.config);
    let qh = app.qh.clone();
    let want = app.bar.config.auto.night_light.clone();
    let gamma = (app.auto.night_move(want.as_ref()) == NightMove::Bind).then(|| Gamma::bind(&*app.registry(), &qh)).flatten();
    let outputs: Vec<WlOutput> = app.outputs.outputs().collect();
    app.auto.night_sync(want.as_ref(), gamma, &outputs, epoch_now(), &qh);
    app.quick_refresh();
}

/// The clock's tick: a look with the clock as it is, then, when a new minute was looked at, an open
/// quick panel repainted (a hold that ended or a ramp step changes the row; nothing is drawn when the
/// rows did not change). A second tick in the same minute does neither.
pub(crate) fn night_tick(app: &mut App) {
    if !app.auto.night_present() {
        return;
    }
    let qh = app.qh.clone();
    if app.auto.night_check(epoch_now(), &qh) {
        app.quick_refresh();
    }
}

/// The row or the Tools entry was used: the native light is toggled, with the clock as it is, and an
/// open quick panel repainted (it says the new state).
pub(crate) fn night_toggle_now(app: &mut App) {
    let qh = app.qh.clone();
    app.auto.night_toggle(epoch_now(), &qh);
    app.quick_refresh();
}

/// The native night light's row now; None without the gamma global.
pub(crate) fn night_row_now(auto: &AutoApp) -> Option<NightRow> {
    auto.night_row(epoch_now())
}

/// The body of the `night-light` reply: what the row says, `Off` without the gamma global.
pub(crate) fn night_body(auto: &AutoApp, epoch: i64) -> NightBody {
    auto.night_row(epoch).map_or(NightBody::Off, body_of)
}

fn body_of(row: NightRow) -> NightBody {
    let (state, in_use) = match row {
        NightRow::Auto => (NightState::Auto, false),
        NightRow::OnUntil(m) => (NightState::OnUntil(m), false),
        NightRow::OffUntil(m) => (NightState::OffUntil(m), false),
        NightRow::InUse => (NightState::Auto, true),
    };
    NightBody::On { state, in_use }
}

/// `night-light` and `night-light auto|on|off` (`shell/socket/glue/mod.rs`): the row from
/// memory and the clock; a choice is taken as the row's own toggle is, and the open panel repainted.
pub(crate) fn night_request(app: &mut App, request: &Request) -> Reply {
    match request {
        Request::NightLight => Reply::NightLight(encode(&night_body(&app.auto, epoch_now()))),
        Request::NightLightSet(to) => {
            let qh = app.qh.clone();
            if !app.auto.night_present() {
                return Reply::Error("night light is off".into());
            }
            if !app.auto.night_set(epoch_now(), *to, &qh) {
                return Reply::Error("night light in use".into());
            }
            app.quick_refresh();
            Reply::Done
        }
        _ => Reply::Error("unexpected request".into()),
    }
}

#[cfg(test)]
mod tests;
