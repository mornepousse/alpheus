//! The automatic behaviours' wiring on the daemon: feeds each machine from the messages the bar
//! already receives and carries out what they order.
//!
//! Never: read a clock or a file inside a machine; keep anything on disk; start a thread; run a
//! command through a shell; log a name, an address or a percentage other than the battery's.
//! See: docs/features/auto.md

use alpheus_bar::state::msg::Msg;
use alpheus_base::log::{exec_word, write as log};
use alpheus_common::exec::executor::Executor;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_shield::auto::auto_shield::AutoShield;
use alpheus_shield::auto::headset::HeadsetPause;
use alpheus_shield::auto::order::Order;
use alpheus_shield::auto::power_acts::PowerActs;
use alpheus_shield::auto::power_saver::PowerSaver;
use alpheus_sources::backlight::named_reading;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::session::players::Players;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::control::Control;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use alpheus_vocab::power::battery::Battery;
use std::time::Instant;

mod night;
pub(crate) use night::night_request;
pub(crate) use night::request::night_row_now;
pub(crate) use night::{auto_changed, night_tick, night_toggle_now};

/// What the machines read besides the message, read by the glue so that a machine never touches a file.
#[derive(Debug, Default)]
pub(crate) struct Ctx {
    /// The backlight device and its level, read when the battery reading can matter.
    pub(crate) backlight: Option<(String, u8)>,
    /// The percent one step of that backlight is worth (`backlight::named_reading`).
    pub(crate) quantum: u8,
    /// Shield's state: Some(on) once the flag was read, None while unknown or without `[shield]`.
    pub(crate) shield: Option<bool>,
}

/// What the automatic behaviours keep on the daemon: one machine per key that is set, none otherwise.
pub(crate) struct AutoApp {
    power: Option<PowerSaver>,
    shield: Option<AutoShield>,
    headset: Option<HeadsetPause>,
    /// The last profile state read, for the power saver's reading of the battery.
    profile: ProfileState,
    /// The battery reading (and the mains) waiting for the profile that follows it in the same
    /// publish (`sources::dbus::messages`): the machine judges the two together, never the battery
    /// against a profile state of the publish before.
    reading: Option<(Option<Battery>, Option<bool>)>,
    /// The night light, with its gamma controls: only with `[auto] night_light` and the compositor's global.
    night: Option<night::NightApp>,
}

impl AutoApp {
    pub(crate) fn new(config: &BarConfig) -> AutoApp {
        let power = config.auto.power_saver.map(|threshold| PowerSaver::new(threshold, config.quick.step));
        let shield = config.auto.shield.as_ref().map(|_| AutoShield::new());
        let headset = config.auto.headset_pause.then(HeadsetPause::new);
        AutoApp { power, shield, headset, profile: ProfileState::default(), reading: None, night: None }
    }

    /// The machines of `config`, made, dropped or told the new threshold: the control center changed
    /// a key. A machine that stays keeps what it did (a saver at a new threshold still undoes its own
    /// profile). Shield's machine follows the key too, but its trusted list is read by the network
    /// thread, so a change of it restarts the daemon (`settings::class`) before it comes here.
    pub(crate) fn sync(&mut self, config: &BarConfig) {
        match (self.power.as_mut(), config.auto.power_saver) {
            (Some(p), Some(threshold)) => p.set_threshold(threshold),
            (None, Some(threshold)) => self.power = Some(PowerSaver::new(threshold, config.quick.step)),
            (_, None) => self.power = None,
        }
        self.headset = match (self.headset.take(), config.auto.headset_pause) {
            (kept, true) => Some(kept.unwrap_or_else(HeadsetPause::new)),
            (_, false) => None,
        };
        self.shield = match (self.shield.take(), config.auto.shield.is_some()) {
            (kept, true) => Some(kept.unwrap_or_else(AutoShield::new)),
            (_, false) => None,
        };
    }

    /// No key is set: no message needs reading.
    pub(crate) fn idle(&self) -> bool {
        self.power.is_none() && self.shield.is_none() && self.headset.is_none()
    }

    /// A message of the bar, before the bar keeps it: fed to the machines, which answer with orders
    /// (the root carries them out). `shield` is Shield's state; `read` lends the media consumer's
    /// players to the closure it is given, and never runs it without a consumer.
    pub(crate) fn on_message(
        &mut self,
        m: &Msg,
        config: &BarConfig,
        shield: Option<bool>,
        read: impl FnOnce(&mut dyn FnMut(&Players)),
    ) -> Vec<Order> {
        if self.idle() {
            return Vec::new();
        }
        let mut ctx = ctx_for(self, config, m);
        ctx.shield = shield;
        let mut orders = self.feed(m, &ctx);
        if let (Msg::Sound(s), Some(headset)) = (m, self.headset.as_mut()) {
            orders.extend(hear(headset, s.as_ref(), Instant::now(), read));
        }
        orders
    }

    /// What `m` makes the machines order: the uplink goes to Shield, the rest to the power saver.
    pub(crate) fn feed(&mut self, m: &Msg, ctx: &Ctx) -> Vec<Order> {
        match (m, self.shield.as_mut()) {
            (Msg::Uplink(u), Some(shield)) => shield.uplink(*u, ctx.shield).map(Order::Shield).into_iter().collect(),
            _ => self.feed_power(m, ctx),
        }
    }

    /// Shield's flag moved (`edge`: Some(on) on a change, None for a plain look) or a Shield command
    /// ended: the machine is told, and judges the uplink again with Shield's state now.
    pub(crate) fn shield_moved(&mut self, edge: Option<bool>, state: Option<bool>) -> Vec<Order> {
        let Some(shield) = self.shield.as_mut() else { return Vec::new() };
        edge.into_iter().for_each(|on| shield.edge(on));
        shield.shield_state(state).map(Order::Shield).into_iter().collect()
    }

    /// A Shield switch failed or was cancelled: not tried again on that connection.
    pub(crate) fn shield_refused(&mut self) {
        self.shield.iter_mut().for_each(AutoShield::refused);
    }

    /// A Shield switch could not be tried (the slot was held): judged again later.
    fn shield_busy(&mut self) {
        self.shield.iter_mut().for_each(AutoShield::busy);
    }

    /// What `m` makes the power saver order. A battery message is kept; the profile message that always
    /// follows it (`Profile(None)` without power-profiles-daemon) carries the judgement.
    fn feed_power(&mut self, m: &Msg, ctx: &Ctx) -> Vec<Order> {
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

/// What `carry_out` leaves to the root, in the order of the orders (`map_auto` delivers each): a
/// bubble to give, a Shield switch to ask (its answer goes back to `AutoApp::shield_started`), a
/// player's control to send.
#[derive(Debug)]
pub(crate) enum Ask {
    Bubble(Incoming),
    Shield(bool),
    Player { unique: String, control: Control },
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
    Ctx { backlight, quantum, shield: None }
}

/// Smart audio's turn for one sound message: nothing unless the default's Bluetooth address moved (a
/// volume drag never reads the players), else the players are read through `read`, which runs its
/// argument on them wherever the media consumer lives. With no consumer the argument never runs: the
/// machine still sees the sink, with no player to pause.
fn hear(headset: &mut HeadsetPause, s: Option<&SoundState>, now: Instant, read: impl FnOnce(&mut dyn FnMut(&Players))) -> Vec<Order> {
    if !headset.moves(s) {
        return Vec::new();
    }
    let mut sent = None;
    read(&mut |players| sent = Some(headset.sound(s, players, now)));
    let sent = sent.unwrap_or_else(|| headset.sound(s, &Players::default(), now));
    player_orders(sent).collect()
}

/// What smart audio asks of each player: a pause or a play to its unique name.
fn player_orders(sent: Vec<(String, Control)>) -> impl Iterator<Item = Order> {
    sent.into_iter().map(|(unique, control)| Order::Player { unique, control })
}

/// The commands and the bubble of what the power saver did.
fn power_orders(acts: PowerActs) -> Vec<Order> {
    let mut orders = Vec::new();
    if let Some(profile) = acts.profile {
        orders.push(Order::Run { argv: vec!["powerprofilesctl".into(), "set".into(), profile.name().into()], what: "auto: profile" });
    }
    if let Some((device, percent)) = acts.brightness {
        let argv = ["brightnessctl", "--class=backlight", &format!("--device={device}"), "set", &format!("{percent}%")];
        orders.push(Order::Run { argv: argv.map(String::from).to_vec(), what: "auto: brightness" });
    }
    if let Some(percent) = acts.saving {
        orders.push(Order::Saving { percent });
    }
    orders
}

impl AutoApp {
    /// What `shield_switch` answered to a Shield order (`Ok`: the command started): an `Err` is told
    /// to the machine, as a command that could not start (`ERR_BUSY`: another command holds the
    /// slot, so it is judged again later) or as a refusal that is not tried again on that connection.
    pub(crate) fn shield_started(&mut self, started: Result<(), &'static str>) {
        match started {
            Ok(()) => {}
            Err(e) if e == alpheus_vocab::shield::shield_ask::ERR_BUSY => self.shield_busy(),
            Err(_) => self.shield_refused(),
        }
    }
}

/// Spawns the commands of `orders` and returns what it leaves to the root: the bubbles to give, the
/// Shield and player orders.
/// With the server not holding the name (`serving` false) a bubble is dropped for good: nothing is
/// retried.
pub(crate) fn carry_out(exec: &dyn Executor, orders: Vec<Order>, serving: bool) -> Vec<Ask> {
    let mut asks = Vec::new();
    // What the power saver's commands did: the bubble that follows them tells only what started.
    let (mut profiled, mut dimmed) = (false, false);
    for order in orders {
        match order {
            Order::Run { argv, what } => {
                let started = run_logged(exec, &argv, what);
                profiled |= started && what == "auto: profile";
                dimmed |= started && what == "auto: brightness";
            }
            Order::Saving { percent } if serving => {
                let how = match (profiled, dimmed) {
                    (true, true) => "power saver on, screen dimmed",
                    (true, false) => "power saver on",
                    (false, true) => "screen dimmed",
                    (false, false) => continue,
                };
                asks.push(Ask::Bubble(bubble("Power saving".into(), format!("Battery at {percent} %: {how}"))));
            }
            Order::Saving { .. } => {}
            Order::Shield(on) => asks.push(Ask::Shield(on)),
            Order::Player { unique, control } => asks.push(Ask::Player { unique, control }),
        }
    }
    asks
}

/// Spawns `argv`, never waiting. The log line is `<what>` (`auto: profile`), or `<what> could not
/// start (<word>)`: the program and its arguments are never named, and `what` is an order's literal.
/// Says whether the command started.
fn run_logged(exec: &dyn Executor, argv: &[String], what: &'static str) -> bool {
    let Some((program, args)) = argv.split_first() else { return false };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn(program, &args) {
        Ok(()) => {
            log(what);
            true
        }
        Err(e) => {
            log(&format!("{what} could not start ({})", exec_word(&e)));
            false
        }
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
