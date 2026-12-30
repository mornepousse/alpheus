//! The worker thread: the one place that runs the backends while the program is up.
//! The backends are `wpctl`, `nmcli`, the daemon's socket, `systemctl` and the rest. Closing is the exception: `run.rs`'s
//! `revert_on_close` asks the daemon to revert an open display trial itself, once the loop is over.
//!
//! The `App` sends `Request`s (read these domains, do this action, make this Diag read) down a
//! channel and gets `Update`s back on another. The thread takes what has piled up, merges it
//! (`coalesce`), runs each request in turn and answers each one as soon as it is done (a refresh
//! streams one `Update` per domain, each as soon as that domain is read). A slow tool
//! (killed after up to 2 s, `run.rs`'s `TOOL_TIMEOUT`) therefore never freezes the screen. The
//! functions that do the reading and the acting (`fetch_with`, `diag_fetch`, `perform`) are plain
//! functions over `Backends`, so the tests call them with fake backends and no thread.
//!
//! Never:
//! - touch the `App`: it only sends `Update`s, so the `App` stays a plain value;
//! - read the process's environment on its own: the health checks read the `Env` they are given
//!   (`run.rs` gives the process's own; everywhere else it is empty, so a test never finds the
//!   session's compositor);
//! - leave a counted action without an answer: each action the `App` counts in flight (`Op::domains`
//!   not empty) gets exactly one `Update::Done` or `Update::Superseded`, so that count always
//!   returns to zero. `Op::FailedRefresh` is not counted (its `domains` are empty): the daemon is
//!   poked once per burst and answered by `Update::Poke`, never `Done`.
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center reads only the visible tab, and a failed domain waits").

pub mod diag_read;
pub mod diag_result;
pub mod domain;
pub mod env;
pub mod fetch;
pub mod op;
pub mod perform;
pub mod request;
pub mod update;

use crate::app::center::tabs::settings;
use crate::backends::set::Backends;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::domain::Domain;
use crate::run::worker::env::{Env, empty_env};
use crate::run::worker::fetch::{diag_fetch, fetch_all};
use crate::run::worker::op::Op;
use crate::run::worker::perform::perform;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use std::sync::mpsc::{self, Receiver, Sender};

/// The worker's answer to an action: `Done`, except the daemon poke, which says more.
pub fn respond(b: &Backends, op: Op) -> Update {
    match op {
        Op::FailedRefresh => Update::Poke(b.poke.failed_refresh()),
        Op::Settings(op) if op.answers() => {
            let r = settings::settings_answer::ask(&*b.settings, &op).map_err(|e| e.to_string());
            Update::SettingsAnswer(op, r)
        }
        op => {
            let r = perform(b, &op);
            Update::Done(op, r)
        }
    }
}

/// Merges the requests that piled up while the worker was busy: the last setting per slider (a
/// volume per node, one brightness), a single refresh (the union of the domains) placed after the
/// actions, then the Diag reads, each made once. Also returns the dropped settings, to be
/// announced as `Update::Superseded`. Every other action is kept, in order, and none is merged
/// with another: a toggle pressed twice runs twice. The one exception is `Op::FailedRefresh`,
/// kept once per burst (its answer is an `Update::Poke`, and it is not a counted action).
pub fn coalesce(reqs: Vec<Request>) -> (Vec<Request>, Vec<Op>) {
    let mut superseded: Vec<Op> = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut refresh: Vec<Domain> = Vec::new();
    let mut diag: Vec<Request> = Vec::new();
    for r in reqs {
        match r {
            // The same read asked twice (F5 pressed twice) is made once.
            Request::Diag(read) => {
                // Only the newest journal read matters: the view has moved on from the older one.
                if matches!(read, DiagRead::Journal(_)) {
                    diag.retain(|d| !matches!(d, Request::Diag(DiagRead::Journal(_))));
                }
                let r = Request::Diag(read);
                if !diag.contains(&r) {
                    diag.push(r);
                }
            }
            Request::Refresh(ds) => {
                for d in ds {
                    if !refresh.contains(&d) {
                        refresh.push(d);
                    }
                }
            }
            // The daemon is poked once per burst, whatever number of actions asked for it.
            Request::Do(Op::FailedRefresh) => {
                if !ops.contains(&Op::FailedRefresh) {
                    ops.push(Op::FailedRefresh);
                }
            }
            Request::Do(op) => {
                // An earlier setting of the same slider is replaced by this one.
                let mut replaced_at = None;
                for (i, earlier) in ops.iter().enumerate() {
                    let same_slider = match (&op, earlier) {
                        (Op::SetVolume(n, _), Op::SetVolume(m, _)) => m == n,
                        (Op::SetBrightness(_), Op::SetBrightness(_)) => true,
                        _ => false,
                    };
                    if same_slider {
                        replaced_at = Some(i);
                        break;
                    }
                }
                if let Some(i) = replaced_at {
                    superseded.push(ops.remove(i)); // at most one: the previous one was already removed
                }
                ops.push(op);
            }
        }
    }
    let mut out: Vec<Request> = ops.into_iter().map(Request::Do).collect();
    if !refresh.is_empty() {
        out.push(Request::Refresh(refresh));
    }
    out.extend(diag);
    (out, superseded)
}

/// Starts the thread over an empty environment (tests); it stops once the request sender is dropped.
pub fn spawn(b: Backends) -> (Sender<Request>, Receiver<Update>) {
    spawn_with(b, empty_env())
}

/// Starts the thread; `env` is what its health checks read. The thread answers each request in
/// the order `coalesce` gives, and ends when the request sender is dropped or the `App` stops
/// listening (a failed send).
pub fn spawn_with(b: Backends, env: Env) -> (Sender<Request>, Receiver<Update>) {
    let (tx_req, rx_req) = mpsc::channel::<Request>();
    let (tx_up, rx_up) = mpsc::channel::<Update>();
    std::thread::spawn(move || {
        while let Ok(first) = rx_req.recv() {
            let mut batch = vec![first];
            while let Ok(r) = rx_req.try_recv() {
                batch.push(r);
            }
            let asked = batch.len();
            let (reqs, superseded) = coalesce(batch);
            // One response per setting, even a dropped one: the app counts
            // its pending actions and must never stay stuck.
            for op in superseded {
                if tx_up.send(Update::Superseded(op)).is_err() {
                    return;
                }
            }
            for req in reqs {
                let sent = match req {
                    Request::Refresh(ds) => ds.into_iter().flat_map(|d| fetch_all(&b, d, &*env)).all(|u| tx_up.send(u).is_ok()),
                    Request::Do(op) => tx_up.send(respond(&b, op)).is_ok(),
                    Request::Diag(read) => {
                        let result = diag_fetch(&b, &read);
                        tx_up.send(Update::Diag(read, result)).is_ok()
                    }
                };
                if !sent {
                    return; // the app has gone away
                }
            }
            if tx_up.send(Update::Answered(asked)).is_err() {
                return;
            }
        }
    });
    (tx_req, rx_up)
}
