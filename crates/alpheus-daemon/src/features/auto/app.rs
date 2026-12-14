//! The automatic behaviours' wiring on the daemon: feeds each machine from the messages the bar
//! already receives and carries out what they order.
//!
//! Never: read a clock or a file inside a machine; keep anything on disk; start a thread; run a
//! command through a shell; log a name, an address or a percentage other than the battery's.
//! See: docs/features/auto.md

use crate::backlight::named_reading;
use crate::config::BarConfig;
use crate::features::auto::{Order, PowerActs, PowerSaver};
use crate::features::battery::Battery;
use crate::log::{exec_word, write as log};
use crate::notify::{Incoming, Urgency};
use crate::session_bus::notifications::minute_now;
use crate::state::Msg;
use crate::system::ProfileState;
use crate::wayland::App;
use alpheus_common::exec::Executor;
use std::time::Instant;

/// What the machines read besides the message, read by the glue so that a machine never touches a file.
#[derive(Debug, Default)]
pub(crate) struct Ctx {
    /// The backlight device and its level, read when the battery reading can matter.
    pub(crate) backlight: Option<(String, u8)>,
    /// The percent one step of that backlight is worth (`backlight::named_reading`).
    pub(crate) quantum: u8,
}

/// What the automatic behaviours keep on the daemon: one machine per key that is set, none otherwise.
pub(crate) struct AutoApp {
    power: Option<PowerSaver>,
    /// The last profile state read, for the power saver's reading of the battery.
    profile: ProfileState,
    /// The battery reading (and the mains) waiting for the profile that follows it in the same
    /// publish (`sources::dbus::messages`): the machine judges the two together, never the battery
    /// against a profile state of the publish before.
    reading: Option<(Option<Battery>, Option<bool>)>,
}

impl AutoApp {
    pub(crate) fn new(config: &BarConfig) -> AutoApp {
        let power = config.auto.power_saver.map(|threshold| PowerSaver::new(threshold, config.quick.step));
        AutoApp { power, profile: ProfileState::default(), reading: None }
    }

    /// No key is set: no message needs reading.
    pub(crate) fn idle(&self) -> bool {
        self.power.is_none()
    }

    /// What `m` makes the machines order. A battery message is kept; the profile message that always
    /// follows it (`Profile(None)` without power-profiles-daemon) carries the judgement.
    pub(crate) fn feed(&mut self, m: &Msg, ctx: &Ctx) -> Vec<Order> {
        let Some(power) = self.power.as_mut() else { return Vec::new() };
        match m {
            Msg::Battery(state) => {
                self.reading = Some((state.as_ref().and_then(|s| s.laptop), state.as_ref().and_then(|s| s.on_mains)));
                Vec::new()
            }
            Msg::Profile(state) => {
                power.quantum(ctx.quantum);
                power.profile(state.as_ref().and_then(|p| p.active));
                self.profile = state.clone().unwrap_or_default();
                let Some((laptop, mains)) = self.reading.take() else { return Vec::new() };
                power_orders(power.battery(laptop, mains, &self.profile, ctx.backlight.clone()))
            }
            _ => Vec::new(),
        }
    }
}

/// The context for `m`: the backlight is read for the profile message that judges a battery reading,
/// and only when the reading can matter (`PowerSaver::wants_brightness`).
pub(crate) fn ctx_for(auto: &AutoApp, config: &BarConfig, m: &Msg) -> Ctx {
    let wanted = match (&auto.power, &auto.reading) {
        (Some(power), Some((laptop, _))) => matches!(m, Msg::Profile(_)) && power.wants_brightness(*laptop),
        _ => false,
    };
    let (backlight, quantum) = match wanted.then(|| named_reading(&config.osd.backlight_dir, &config.osd.backlight)).flatten() {
        Some((name, level, quantum)) => (Some((name, level)), quantum),
        None => (None, 0),
    };
    Ctx { backlight, quantum }
}

/// The commands and the bubble of what the power saver did.
fn power_orders(acts: PowerActs) -> Vec<Order> {
    let mut orders = Vec::new();
    if let Some(profile) = acts.profile {
        orders.push(Order::Run { argv: vec!["powerprofilesctl".into(), "set".into(), profile.name().into()], what: "auto: profile" });
    }
    let dimmed = acts.brightness.is_some();
    if let Some((device, percent)) = acts.brightness {
        let argv = ["brightnessctl", "--class=backlight", &format!("--device={device}"), "set", &format!("{percent}%")];
        orders.push(Order::Run { argv: argv.map(String::from).to_vec(), what: "auto: brightness" });
    }
    if let Some(percent) = acts.saving {
        let how = match (acts.profile.is_some(), dimmed) {
            (true, true) => "power saver on, screen dimmed",
            (true, false) => "power saver on",
            _ => "screen dimmed",
        };
        orders.push(Order::Notify { summary: "Power saving".into(), body: format!("Battery at {percent} %: {how}") });
    }
    orders
}

impl App {
    /// A message of the bar (before the bar keeps it): fed to the machines, which answer with orders.
    pub(crate) fn auto_feed(&mut self, m: &Msg) {
        if self.auto.idle() {
            return;
        }
        let ctx = ctx_for(&self.auto, &self.bar.config, m);
        let orders = self.auto.feed(m, &ctx);
        self.auto_run(orders);
    }

    /// Carries out what the machines ordered: the commands now, the bubbles through the server.
    pub(crate) fn auto_run(&mut self, orders: Vec<Order>) {
        let serving = self.notifications().is_some_and(|n| n.held());
        for n in carry_out(&*self.exec, orders, serving) {
            // The closure runs on the notification server (`Notifications`), as the battery's alerts do.
            self.notify_act(move |s| {
                s.act(|c| {
                    c.notify(n, Instant::now(), minute_now());
                    c.take_effects()
                });
            });
        }
    }
}

/// Spawns the commands of `orders` and returns the bubbles to give. With the server not holding the
/// name (`serving` false) a bubble is dropped for good: nothing is retried.
fn carry_out(exec: &dyn Executor, orders: Vec<Order>, serving: bool) -> Vec<Incoming> {
    let mut bubbles = Vec::new();
    for order in orders {
        match order {
            Order::Run { argv, what } => run_logged(exec, &argv, what),
            Order::Notify { summary, body } if serving => bubbles.push(bubble(summary, body)),
            Order::Notify { .. } => {}
        }
    }
    bubbles
}

/// Spawns `argv`, never waiting. The log line is `<what>` (`auto: profile`), or `<what> could not
/// start (<word>)`: the program and its arguments are never named, and `what` is an order's literal.
fn run_logged(exec: &dyn Executor, argv: &[String], what: &'static str) {
    let Some((program, args)) = argv.split_first() else { return };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn(program, &args) {
        Ok(()) => log(what),
        Err(e) => log(&format!("{what} could not start ({})", exec_word(&e))),
    }
}

/// The bubble of an automatic change: normal urgency, kept by the server's usual rules.
fn bubble(summary: String, body: String) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary,
        body,
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
    }
}

#[cfg(test)]
mod tests;
