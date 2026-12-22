//! Shield mode's transitions, without the daemon's state: each takes what it reads (`Ctx`) and
//! answers a list of `Out`, which the root carries out in order (`startup/route/shield.rs`).
//!
//! Never: name `App`, start a worker, open a surface or touch the bar, the hooks, automatic Shield or
//! the quick panel: those are `Out`s. Run only the argv the user configured; log no device, command
//! or path.
//!
//! See: docs/features/shield.md, docs/decisions.md ("The quiet features are leaves").

use super::{ListFor, ShieldApp, Waiter};
use crate::features::quick::shield::ShieldAsk;
use crate::features::shield::usb::{Parsed, UsbDevice, allow_argv};
use crate::features::shield::{
    DevicesPlan, ERR_BUSY, ERR_NO_ALLOW, ERR_OFF, ERR_UNKNOWN, Edge, Finish, Job, NoticeKind, Reason, RunOutcome,
    ShieldMail, ShieldView, VerbPlan, device_name, devices_body, picked, picker, plan_allow_id, plan_devices, plan_verb, read_flag,
    status_text,
};
use crate::log::write as log;
use crate::shell::socket::glue::reply_guarded;
use crate::shell::socket::{Conn, Pending};
use alpheus_common::launcher_ipc::{Reply, Request};
use alpheus_common::wire::shield::{DEVICES_SHOWN, encode};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::Instant;

/// What a transition reads of the rest of the daemon.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ctx {
    /// The flag's directory is watched (else it is read again after each command, at each panel
    /// open and at a switch's deadline, never on a timer).
    pub(crate) watched: bool,
    /// The quick panel is open: a listing is kept for it and shown in it.
    pub(crate) quick_open: bool,
    pub(crate) now: Instant,
}

/// What the root does after a transition, in order.
pub(crate) enum Out {
    /// `Bar.shield` follows the model.
    Publish,
    /// The timer follows the model.
    Timer,
    Notice(NoticeKind),
    /// The flag's edge: the hooks hear it (true: on).
    Hooks(bool),
    /// Automatic Shield hears what the flag did and runs what it orders.
    Auto(Option<Edge>),
    /// A switch failed: automatic Shield is told.
    AutoRefused,
    /// One worker for one job; its report comes back as `Mail::Shield`.
    Spawn(Job, u64, Vec<String>),
    /// A read's result for the open quick panel's detail.
    QuickListed(Result<Vec<UsbDevice>, ()>),
    /// An `allow` ended (`failed`: it did not): the panel's tag goes.
    QuickAllowDone {
        id: u32,
        failed: bool,
    },
    /// The panel's `allow` was refused at once: the tag goes, nothing is read again.
    QuickAllowRefused(u32),
    /// The picker of blocked devices opens for `pending`.
    Picker {
        lines: Vec<String>,
        ids: Vec<(u32, String)>,
        pending: Pending,
    },
}

impl ShieldApp {
    /// Reads the flag once and seeds the model (no notice, no hook), once the watch is armed.
    pub(crate) fn start(&mut self) -> Vec<Out> {
        let now = read_flag(self.flag());
        self.model.observe(now);
        if self.model.first_unknown() {
            log("shield: the flag cannot be read");
        }
        vec![Out::Publish, Out::Auto(None)]
    }

    /// The flag's directory reported a change (or the queue overflowed), or a re-read is due: one
    /// reading, an edge logged and announced, the attempt it ends settled, the view refreshed.
    pub(crate) fn readable(&mut self, ctx: Ctx) -> (Option<Edge>, Vec<Out>) {
        let (edge, finish) = self.model.flag(read_flag(self.flag()), ctx.now);
        if self.model.first_unknown() {
            log("shield: the flag cannot be read");
        }
        let mut outs = Vec::new();
        match edge {
            Some(Edge::On) => log("shield: now on"),
            Some(Edge::Off) => log("shield: now off"),
            None => {}
        }
        outs.extend(finish.into_iter().flat_map(|f| self.finish(f, ctx)));
        match edge {
            Some(Edge::On) => outs.push(Out::Notice(NoticeKind::On)),
            Some(Edge::Off) => outs.push(Out::Notice(NoticeKind::Off)),
            None => {}
        }
        outs.extend(edge.map(|e| Out::Hooks(e == Edge::On)));
        outs.extend([Out::Publish, Out::Timer, Out::Auto(edge)]);
        (edge, outs)
    }

    /// Starts the switch to `target` (the other state than the one known): Err says why not.
    pub(crate) fn switch(&mut self, target: bool) -> Result<Vec<Out>, &'static str> {
        let (target, generation, argv) = self.begin_switch(target)?;
        log(if target { "shield: on" } else { "shield: off" });
        Ok(vec![Out::Spawn(Job::Switch(target), generation, argv), Out::Publish, Out::Timer])
    }

    /// Allows the blocked device `id`, which the notice names `name`: Err says why not.
    pub(crate) fn allow(&mut self, id: u32, name: String, now: Instant) -> Result<Vec<Out>, &'static str> {
        let argv = allow_argv(&self.config.allow, id).ok_or(ERR_NO_ALLOW)?;
        let generation = self.model.begin_allow(id, name, now).ok_or(ERR_BUSY)?;
        log("shield: allow");
        Ok(vec![Out::Spawn(Job::Allow(id), generation, argv), Out::Publish])
    }

    /// Reads the blocked devices; an asker while one read runs joins it.
    pub(crate) fn list(&mut self, why: ListFor) -> Vec<Out> {
        let argv = self.config.blocked_argv().to_vec();
        if argv.is_empty() {
            return Vec::new();
        }
        if !self.askers.contains(&why) {
            self.askers.push(why);
        }
        if self.model.begin_list() { vec![Out::Spawn(Job::List, 0, argv)] } else { Vec::new() }
    }

    /// A worker's report: its slot freed, the live attempt's result handled, and in the degraded
    /// mode (no watch) the flag read again after a command.
    pub(crate) fn mail(&mut self, m: ShieldMail, ctx: Ctx) -> Vec<Out> {
        let ShieldMail::Done { job, outcome, .. } = &m;
        let acted = *job != Job::List;
        let mut outs = Vec::new();
        // A switch that failed (a non-zero exit, a signal, a program that would not start) is judged
        // after one look at the flag, watched or not: a flag that did reach its target ends the
        // attempt as a success, so "Shield unchanged" never contradicts an immediate "Shield on".
        if matches!(job, Job::Switch(_)) && *outcome != RunOutcome::Exited(Some(0)) {
            outs.extend(self.readable(ctx).1);
        }
        let finish = self.model.done(m, ctx.now);
        outs.extend(finish.into_iter().flat_map(|f| self.finish(f, ctx)));
        if acted && !ctx.watched {
            outs.extend(self.readable(ctx).1);
        }
        // The command ended: its slot is free, so a switch that met it can be judged again.
        outs.extend([Out::Publish, Out::Timer, Out::Auto(None)]);
        outs
    }

    /// The timer fired: calloop dropped it (`fired` records that), then the model decides. The flag
    /// is read once more before the judgement, watched or not (never polled): a change nobody told us
    /// about ends the attempt as a success, not as "unchanged".
    pub(crate) fn tick(&mut self, ctx: Ctx) -> Vec<Out> {
        self.timer.fired();
        let mut outs = self.readable(ctx).1;
        outs.extend(self.model.expired(ctx.now).into_iter().flat_map(|f| self.finish(f, ctx)));
        outs.extend([Out::Publish, Out::Timer]);
        outs
    }

    /// The timer follows the model: armed while a switch waits, removed otherwise.
    pub(crate) fn sync_timer<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, tick: fn(&mut D, Instant)) {
        self.timer.sync_opt(handle, self.model.deadline(), tick);
    }

    /// What a command's or a read's end means: a line from the closed list, a notice, the listing kept.
    fn finish(&mut self, f: Finish, ctx: Ctx) -> Vec<Out> {
        match f {
            // The flag's edge logs and announces it (whoever made the change).
            Finish::Switched(_) => Vec::new(),
            Finish::SwitchFailed(target, why) => {
                log(&format!("shield: switching {} failed ({})", if target { "on" } else { "off" }, why.text()));
                vec![Out::AutoRefused, Out::Notice(NoticeKind::SwitchFailed)]
            }
            Finish::Allowed(id, name) => {
                // The device is no longer blocked: its id must not be allowed a second time.
                self.known.retain(|(known, _)| *known != id);
                vec![Out::QuickAllowDone { id, failed: false }, Out::Notice(NoticeKind::Allowed(name))]
            }
            Finish::AllowFailed(id, why) => {
                log(&format!("shield: allow failed ({})", why.text()));
                vec![Out::QuickAllowDone { id, failed: true }, Out::Notice(NoticeKind::AllowFailed)]
            }
            Finish::Listed(parsed) => self.listed(parsed, ctx),
            Finish::ListFailed(why) => {
                log(&format!("shield: listing failed ({})", why.text()));
                self.askers.clear();
                self.known.clear();
                let mut outs = self.answer_waiting(Err(why));
                if ctx.quick_open {
                    outs.push(Out::QuickListed(Err(())));
                    self.listing = Some(Err(why));
                }
                outs
            }
        }
    }

    fn listed(&mut self, parsed: Parsed, ctx: Ctx) -> Vec<Out> {
        if parsed.more {
            log("shield: more than 64 blocked devices; the rest not listed");
        }
        self.askers.clear();
        self.known = parsed.devices.iter().take(DEVICES_SHOWN).map(|d| (d.id, d.name.clone())).collect();
        let mut outs = self.answer_waiting(Ok(&parsed));
        // Kept only for an open panel (the allow's device name; nothing resident while closed).
        if ctx.quick_open {
            outs.push(Out::QuickListed(Ok(parsed.devices.clone())));
            self.listing = Some(Ok(parsed));
        }
        outs
    }

    /// The read ended: each waiting verb is answered (the status text, or the picker opened).
    fn answer_waiting(&mut self, result: Result<&Parsed, Reason>) -> Vec<Out> {
        // `take` moves the waiting clients out and leaves an empty list behind, so each is answered once.
        let (waiting, state) = (std::mem::take(&mut self.waiting), self.model.state());
        let mut outs = Vec::new();
        for waiter in waiting {
            match waiter {
                Waiter::Devices(pending) => pending.reply(&Reply::ShieldDevices(encode(&devices_body(state, result)))),
                Waiter::Status(pending) => pending.reply(&Reply::Shield(status_text(state, Some(result)))),
                Waiter::Picker(pending) => outs.extend(picker_answer(state, result, pending)),
            }
        }
        outs
    }

    /// A verb from the launcher socket, the module being configured. Answered at once, or the
    /// connection kept while the blocked devices are read (`status`, `allow`).
    pub(crate) fn verb(&mut self, request: &Request, conn: Conn, ctx: Ctx) -> Vec<Out> {
        // Degraded (no watch): the flag is read again now, so the verb acts on the truth.
        let mut outs = if ctx.watched { Vec::new() } else { self.readable(ctx).1 };
        let context = self.verb_ctx();
        match request {
            Request::Shield(verb) => match plan_verb(*verb, &context) {
                VerbPlan::Answer(r) => reply_planned(conn, r),
                VerbPlan::Switch(target) => reply_started(conn, self.switch(target), &mut outs),
                VerbPlan::StatusRead => outs.extend(self.wait(Waiter::Status(conn.into_pending()))),
                VerbPlan::AllowRead => outs.extend(self.wait(Waiter::Picker(conn.into_pending()))),
            },
            Request::ShieldDevices => match plan_devices(&context) {
                DevicesPlan::Answer(body) => reply_guarded(conn, &Reply::ShieldDevices(encode(&body))),
                DevicesPlan::Read => outs.extend(self.wait(Waiter::Devices(conn.into_pending()))),
            },
            Request::ShieldAllowId(id) => {
                let known: Vec<u32> = self.known.iter().map(|(id, _)| *id).collect();
                let name = self.known.iter().find(|(known, _)| known == id).map_or_else(|| "?".into(), |(_, name)| name.clone());
                let started = plan_allow_id(&context, &known, *id).and_then(|()| self.allow(*id, name, ctx.now));
                reply_started(conn, started, &mut outs);
            }
            _ => reply_guarded(conn, &Reply::Error("not a shield request".into())),
        }
        outs
    }

    /// Keeps `w` until the read of the blocked devices ends (one is started if none runs).
    fn wait(&mut self, w: Waiter) -> Vec<Out> {
        self.waiting.push(w);
        self.list(ListFor::Verb)
    }

    /// The picker's answer: a chosen position runs `allow` for that device (the client hears Done, or
    /// why not); anything else (typed text, Escape) runs nothing and cancels.
    pub(crate) fn picked(&mut self, ids: &[(u32, String)], reply: Reply, now: Instant) -> (Reply, Vec<Out>) {
        let Some((id, name)) = picked(ids, reply) else { return (Reply::Cancelled, Vec::new()) };
        // The picker may have stayed open while the mode went off (or became unreadable): the allow
        // is only for a mode that is on, as when the picker was asked for.
        let started = if self.model.state() == Some(true) { self.allow(id, name, now) } else { Err(ERR_OFF) };
        match started {
            Ok(outs) => (Reply::Done, outs),
            Err(why) => (refused(why), Vec::new()),
        }
    }

    /// What the quick panel's Shield row asks; a refusal is one fixed line, and the panel's tag goes.
    pub(crate) fn ask(&mut self, ask: ShieldAsk, view: Option<ShieldView>, now: Instant) -> Vec<Out> {
        let started = match ask {
            ShieldAsk::Toggle => match toggle_target(view) {
                Some(target) => self.switch(target),
                None => Err(ERR_UNKNOWN),
            },
            ShieldAsk::Allow(id) => {
                let name = device_name(self.listing.as_ref(), id);
                self.allow(id, name, now)
            }
        };
        match (started, ask) {
            (Ok(outs), _) => outs,
            (Err(why), ShieldAsk::Allow(id)) => {
                log(&format!("shield: not started ({why})"));
                vec![Out::QuickAllowRefused(id)]
            }
            (Err(why), ShieldAsk::Toggle) => {
                log(&format!("shield: not started ({why})"));
                Vec::new()
            }
        }
    }

    /// Before a panel is built: the view is fresh (a stale `failed` never shows) and, with no watch
    /// on the flag, the flag is read again (degraded mode: at each panel open).
    pub(crate) fn before_panel(&mut self, ctx: Ctx) -> Vec<Out> {
        if ctx.watched { vec![Out::Publish] } else { self.readable(ctx).1 }
    }

    /// The panel wants a read of the blocked devices (it opened on the detail, or the mode came on).
    pub(crate) fn panel_wants_read(&mut self, wanted: bool) -> Vec<Out> {
        if wanted { self.list(ListFor::Detail) } else { Vec::new() }
    }

    /// The panel's row `failed` ended: the model's cleared, the view republished.
    pub(crate) fn failed_due(&mut self, now: Instant) -> Vec<Out> {
        self.model.due(now);
        vec![Out::Publish]
    }
}

/// The state a click on the Shield row switches to: the other one than the bar shows, None when the
/// state is unknown.
pub(crate) fn toggle_target(view: Option<ShieldView>) -> Option<bool> {
    match view {
        Some(ShieldView { state: Some(on), .. }) => Some(!on),
        _ => None,
    }
}

/// A verb the plan answered at once: an error is one fixed line.
fn reply_planned(conn: Conn, r: Reply) {
    if let Reply::Error(why) = &r {
        log(&format!("shield: not started ({why})"));
    }
    reply_guarded(conn, &r);
}

/// A verb that started something: Done and its `Out`s, or why not.
fn reply_started(conn: Conn, started: Result<Vec<Out>, &'static str>, outs: &mut Vec<Out>) {
    let r = match started {
        Ok(more) => {
            outs.extend(more);
            Reply::Done
        }
        Err(why) => refused(why),
    };
    reply_guarded(conn, &r);
}

/// Why a start was refused: the fixed line and the reply.
fn refused(why: &'static str) -> Reply {
    log(&format!("shield: not started ({why})"));
    Reply::Error(why.into())
}

/// One picker's waiter once the read ended: nothing blocked is a notice, a list opens the picker.
fn picker_answer(state: Option<bool>, result: Result<&Parsed, Reason>, pending: Pending) -> Vec<Out> {
    match (state, result) {
        (Some(true), Ok(parsed)) if parsed.devices.is_empty() => {
            pending.reply(&Reply::Done);
            vec![Out::Notice(NoticeKind::NothingBlocked)]
        }
        (Some(true), Ok(parsed)) => {
            let (lines, ids) = picker(&parsed.devices);
            vec![Out::Picker { lines, ids, pending }]
        }
        (Some(true), Err(_)) => {
            pending.reply(&Reply::Error("cannot list the blocked USB devices".into()));
            Vec::new()
        }
        // The mode went off (or unreadable) while the list was read.
        (_, _) => {
            pending.reply(&refused(ERR_OFF));
            Vec::new()
        }
    }
}
