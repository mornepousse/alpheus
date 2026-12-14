//! The automatic behaviours' wiring on the daemon: feeds each machine from the messages the bar
//! already receives and carries out what they order.
//!
//! Never: read a clock or a file inside a machine; keep anything on disk; start a thread; run a
//! command through a shell; log a name, an address or a percentage other than the battery's.
//! See: docs/features/auto.md

use crate::config::BarConfig;
use crate::features::auto::Order;
use crate::log::{exec_word, write as log};
use crate::notify::{Incoming, Urgency};
use crate::session_bus::notifications::minute_now;
use crate::state::Msg;
use crate::wayland::App;
use alpheus_common::exec::Executor;
use std::time::Instant;

/// What the automatic behaviours keep on the daemon: one machine per key that is set, none otherwise.
pub(crate) struct AutoApp {}

impl AutoApp {
    pub(crate) fn new(_config: &BarConfig) -> AutoApp {
        AutoApp {}
    }

    /// No key is set: no message needs reading.
    pub(crate) fn idle(&self) -> bool {
        true
    }

    /// What `m` makes the machines order.
    pub(crate) fn feed(&mut self, _m: &Msg) -> Vec<Order> {
        Vec::new()
    }
}

impl App {
    /// A message of the bar (before the bar keeps it): fed to the machines, which answer with orders.
    pub(crate) fn auto_feed(&mut self, m: &Msg) {
        if self.auto.idle() {
            return;
        }
        let orders = self.auto.feed(m);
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

/// Spawns `argv`, never waiting. The log line is `auto: <what>`, or `auto: <what> could not start
/// (<word>)`: the program and its arguments are never named.
fn run_logged(exec: &dyn Executor, argv: &[String], what: &str) {
    let Some((program, args)) = argv.split_first() else { return };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn(program, &args) {
        Ok(()) => log(&format!("auto: {what}")),
        Err(e) => log(&format!("auto: {what} could not start ({})", exec_word(&e))),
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
