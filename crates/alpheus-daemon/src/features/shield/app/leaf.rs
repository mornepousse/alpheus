//! Shield mode's transitions, without the daemon's state: each takes what it reads as arguments (the
//! flag is watched, the quick panel is open, the instant) and answers one `Out`, which the root
//! carries out (`startup/route/shield.rs`).
//!
//! Never: name `App`, start a worker, open a surface or touch the bar, the hooks, automatic Shield or
//! the quick panel: those are `Out`s. Run only the argv the user configured; log no device, command
//! or path.
//!
//! See: docs/features/shield.md, docs/decisions.md ("The quiet features are leaves").

use super::out::Out;
use super::{ListFor, ShieldApp, Waiter};
use crate::shell::socket::conn::Conn;
use crate::shell::socket::glue::reply_guarded;
use crate::shell::socket::pending::Pending;
use alpheus_base::log::write as log;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::wire::shield::{DEVICES_SHOWN, encode};
use alpheus_shield::shield::notice_kind::NoticeKind;
use alpheus_shield::shield::run::job::Job;
use alpheus_shield::shield::run::run_outcome::RunOutcome;
use alpheus_shield::shield::run::shield_mail::ShieldMail;
use alpheus_shield::shield::state::edge::Edge;
use alpheus_shield::shield::state::finish::Finish;
use alpheus_shield::shield::state::flag::read_flag;
use alpheus_shield::shield::state::reason::Reason;
use alpheus_shield::shield::usb::{Parsed, allow_argv};
use alpheus_shield::shield::verbs::allow::device_name;
use alpheus_shield::shield::verbs::allow::picked;
use alpheus_shield::shield::verbs::allow::picker;
use alpheus_shield::shield::verbs::allow::plan_allow_id;
use alpheus_shield::shield::verbs::devices_plan::DevicesPlan;
use alpheus_shield::shield::verbs::devices_plan::devices_body;
use alpheus_shield::shield::verbs::devices_plan::plan_devices;
use alpheus_shield::shield::verbs::refusals::ERR_NO_ALLOW;
use alpheus_shield::shield::verbs::refusals::ERR_NOT_CONFIGURED;
use alpheus_shield::shield::verbs::refusals::ERR_OFF;
use alpheus_shield::shield::verbs::refusals::ERR_UNKNOWN;
use alpheus_shield::shield::verbs::status::status_text;
use alpheus_shield::shield::verbs::verb_plan::VerbPlan;
use alpheus_shield::shield::verbs::verb_plan::plan_verb;
use alpheus_vocab::shield::quick_out::QuickOut;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;
use alpheus_vocab::shield::shield_ask::ShieldAsk;
use alpheus_vocab::shield::shield_view::ShieldView;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::Instant;

impl ShieldApp {
    /// Reads the flag once and seeds the model (no notice, no hook), once the watch is armed.
    pub(crate) fn start(&mut self) -> Out {
        let now = read_flag(self.flag());
        self.model.observe(now);
        if self.model.first_unknown() {
            log("shield: the flag cannot be read");
        }
        Out::published().auto(Some(None))
    }

    /// The flag's directory reported a change (or the queue overflowed), or a re-read is due: one
    /// reading, an edge logged and announced, the attempt it ends settled, the view refreshed.
    pub(crate) fn readable(&mut self, quick_open: bool, now: Instant) -> (Option<Edge>, Out) {
        let (edge, finish) = self.model.flag(read_flag(self.flag()), now);
        if self.model.first_unknown() {
            log("shield: the flag cannot be read");
        }
        match edge {
            Some(Edge::On) => log("shield: now on"),
            Some(Edge::Off) => log("shield: now off"),
            None => {}
        }
        let mut out = finish.into_iter().fold(Out::default(), |out, f| out.then(self.finish(f, quick_open)));
        match edge {
            Some(Edge::On) => out = out.then(Out::noticed(NoticeKind::On)),
            Some(Edge::Off) => out = out.then(Out::noticed(NoticeKind::Off)),
            None => {}
        }
        (edge, out.hooking(edge).then(Out::followed(edge)))
    }

    /// Starts the switch to `target` (the other state than the one known): Err says why not.
    pub(crate) fn switch(&mut self, target: bool) -> Result<Out, &'static str> {
        let (target, generation, argv) = self.begin_switch(target)?;
        log(if target { "shield: on" } else { "shield: off" });
        Ok(Out::spawned(Job::Switch(target), generation, argv).then(Out::tracked()))
    }

    /// Allows the blocked device `id`, which the notice names `name`: Err says why not.
    pub(crate) fn allow(&mut self, id: u32, name: String, now: Instant) -> Result<Out, &'static str> {
        let argv = allow_argv(&self.config.allow, id).ok_or(ERR_NO_ALLOW)?;
        let generation = self.model.begin_allow(id, name, now).ok_or(ERR_BUSY)?;
        log("shield: allow");
        Ok(Out::spawned(Job::Allow(id), generation, argv).then(Out::published()))
    }

    /// Reads the blocked devices; an asker while one read runs joins it.
    pub(crate) fn list(&mut self, why: ListFor) -> Out {
        let argv = self.config.blocked_argv().to_vec();
        if argv.is_empty() {
            return Out::default();
        }
        if !self.askers.contains(&why) {
            self.askers.push(why);
        }
        if self.model.begin_list() { Out::spawned(Job::List, 0, argv) } else { Out::default() }
    }

    /// A worker's report: its slot freed, the live attempt's result handled, and in the degraded
    /// mode (no watch) the flag read again after a command.
    pub(crate) fn mail(&mut self, m: ShieldMail, watched: bool, quick_open: bool, now: Instant) -> Out {
        let ShieldMail::Done { job, outcome, .. } = &m;
        let acted = *job != Job::List;
        let mut out = Out::default();
        // A switch that failed (a non-zero exit, a signal, a program that would not start) is judged
        // after one look at the flag, watched or not: a flag that did reach its target ends the
        // attempt as a success, so "Shield unchanged" never contradicts an immediate "Shield on".
        if matches!(job, Job::Switch(_)) && *outcome != RunOutcome::Exited(Some(0)) {
            out = out.then(self.readable(quick_open, now).1);
        }
        let finish = self.model.done(m, now);
        out = finish.into_iter().fold(out, |out, f| out.then(self.finish(f, quick_open)));
        if acted && !watched {
            out = out.then(self.readable(quick_open, now).1);
        }
        // The command ended: its slot is free, so a switch that met it can be judged again.
        out.then(Out::followed(None))
    }

    /// The timer fired: calloop dropped it (`fired` records that), then the model decides. The flag
    /// is read once more before the judgement, watched or not (never polled): a change nobody told us
    /// about ends the attempt as a success, not as "unchanged".
    pub(crate) fn tick(&mut self, quick_open: bool, now: Instant) -> Out {
        self.timer.fired();
        let mut out = self.readable(quick_open, now).1;
        out = self.model.expired(now).into_iter().fold(out, |out, f| out.then(self.finish(f, quick_open)));
        out.then(Out::tracked())
    }

    /// The view the bar should show now: None when `shown` is already it.
    pub(crate) fn published(&self, shown: Option<ShieldView>, now: Instant) -> Option<ShieldView> {
        let view = self.model.view(&self.config, now);
        (shown != Some(view)).then_some(view)
    }

    /// The timer follows the model: armed while a switch waits, removed otherwise.
    pub(crate) fn sync_timer<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, tick: fn(&mut D, Instant)) {
        self.timer.sync_opt(handle, self.model.deadline(), tick);
    }

    /// What a command's or a read's end means: a line from the closed list, a notice, the listing kept.
    fn finish(&mut self, f: Finish, quick_open: bool) -> Out {
        match f {
            // The flag's edge logs and announces it (whoever made the change).
            Finish::Switched(_) => Out::default(),
            Finish::SwitchFailed(target, why) => {
                log(&format!("shield: switching {} failed ({})", if target { "on" } else { "off" }, why.text()));
                Out::refused_switch()
            }
            Finish::Allowed(id, name) => {
                // The device is no longer blocked: its id must not be allowed a second time.
                self.known.retain(|(known, _)| *known != id);
                Out::noticed(NoticeKind::Allowed(name)).then(Out::with_quick(QuickOut::AllowDone { id, failed: false }))
            }
            Finish::AllowFailed(id, why) => {
                log(&format!("shield: allow failed ({})", why.text()));
                Out::noticed(NoticeKind::AllowFailed).then(Out::with_quick(QuickOut::AllowDone { id, failed: true }))
            }
            Finish::Listed(parsed) => self.listed(parsed, quick_open),
            Finish::ListFailed(why) => {
                log(&format!("shield: listing failed ({})", why.text()));
                self.askers.clear();
                self.known.clear();
                let out = self.answer_waiting(Err(why));
                if !quick_open {
                    return out;
                }
                self.listing = Some(Err(why));
                out.then(Out::with_quick(QuickOut::Listed(Err(()))))
            }
        }
    }

    fn listed(&mut self, parsed: Parsed, quick_open: bool) -> Out {
        if parsed.more {
            log("shield: more than 64 blocked devices; the rest not listed");
        }
        self.askers.clear();
        self.known = parsed.devices.iter().take(DEVICES_SHOWN).map(|d| (d.id, d.name.clone())).collect();
        let out = self.answer_waiting(Ok(&parsed));
        // Kept only for an open panel (the allow's device name; nothing resident while closed).
        if !quick_open {
            return out;
        }
        let shown = Out::with_quick(QuickOut::Listed(Ok(parsed.devices.clone())));
        self.listing = Some(Ok(parsed));
        out.then(shown)
    }

    /// The read ended: each waiting verb is answered (the status text, or the picker opened).
    fn answer_waiting(&mut self, result: Result<&Parsed, Reason>) -> Out {
        // `take` moves the waiting clients out and leaves an empty list behind, so each is answered once.
        let (waiting, state) = (std::mem::take(&mut self.waiting), self.model.state());
        let mut out = Out::default();
        for waiter in waiting {
            match waiter {
                Waiter::Devices(pending) => pending.reply(&Reply::ShieldDevices(encode(&devices_body(state, result)))),
                Waiter::Status(pending) => pending.reply(&Reply::Shield(status_text(state, Some(result)))),
                Waiter::Picker(pending) => out = out.then(picker_answer(state, result, pending)),
            }
        }
        out
    }

    /// A verb from the launcher socket, the module being configured. Answered at once, or the
    /// connection kept while the blocked devices are read (`status`, `allow`).
    pub(crate) fn verb(&mut self, request: &Request, conn: Conn, watched: bool, quick_open: bool, now: Instant) -> Out {
        // Degraded (no watch): the flag is read again now, so the verb acts on the truth.
        let mut out = if watched { Out::default() } else { self.readable(quick_open, now).1 };
        let context = self.verb_ctx();
        match request {
            Request::Shield(verb) => match plan_verb(*verb, &context) {
                VerbPlan::Answer(r) => reply_planned(conn, r),
                VerbPlan::Switch(target) => out = reply_started(conn, self.switch(target), out),
                VerbPlan::StatusRead => out = out.then(self.wait(Waiter::Status(conn.into_pending()))),
                VerbPlan::AllowRead => out = out.then(self.wait(Waiter::Picker(conn.into_pending()))),
            },
            Request::ShieldDevices => match plan_devices(&context) {
                DevicesPlan::Answer(body) => reply_guarded(conn, &Reply::ShieldDevices(encode(&body))),
                DevicesPlan::Read => out = out.then(self.wait(Waiter::Devices(conn.into_pending()))),
            },
            Request::ShieldAllowId(id) => {
                let known: Vec<u32> = self.known.iter().map(|(id, _)| *id).collect();
                let name = self.known.iter().find(|(known, _)| known == id).map_or_else(|| "?".into(), |(_, name)| name.clone());
                let started = plan_allow_id(&context, &known, *id).and_then(|()| self.allow(*id, name, now));
                out = reply_started(conn, started, out);
            }
            _ => reply_guarded(conn, &Reply::Error("not a shield request".into())),
        }
        out
    }

    /// Keeps `w` until the read of the blocked devices ends (one is started if none runs).
    fn wait(&mut self, w: Waiter) -> Out {
        self.waiting.push(w);
        self.list(ListFor::Verb)
    }

    /// A verb from the launcher socket for a Shield that may not exist: without one the client hears
    /// that it is not configured.
    pub(crate) fn answer(
        shield: Option<&mut ShieldApp>,
        request: &Request,
        conn: Conn,
        watched: bool,
        quick_open: bool,
        now: Instant,
    ) -> Out {
        match shield {
            Some(sh) => sh.verb(request, conn, watched, quick_open, now),
            None => {
                reply_guarded(conn, &Reply::Error(ERR_NOT_CONFIGURED.into()));
                Out::default()
            }
        }
    }

    /// The picker's answer when there is no Shield (the mode went off with the picker open).
    pub(crate) fn picked_off() -> Reply {
        refused(ERR_OFF)
    }

    /// The picker's answer: a chosen position runs `allow` for that device (the client hears Done, or
    /// why not); anything else (typed text, Escape) runs nothing and cancels.
    pub(crate) fn picked(&mut self, ids: &[(u32, String)], reply: Reply, now: Instant) -> (Reply, Out) {
        let Some((id, name)) = picked(ids, reply) else { return (Reply::Cancelled, Out::default()) };
        // The picker may have stayed open while the mode went off (or became unreadable): the allow
        // is only for a mode that is on, as when the picker was asked for.
        let started = if self.model.state() == Some(true) { self.allow(id, name, now) } else { Err(ERR_OFF) };
        match started {
            Ok(out) => (Reply::Done, out),
            Err(why) => (refused(why), Out::default()),
        }
    }

    /// What the quick panel's Shield row asks; a refusal is one fixed line, and the panel's tag goes.
    pub(crate) fn ask(&mut self, ask: ShieldAsk, view: Option<ShieldView>, now: Instant) -> Out {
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
            (Ok(out), _) => out,
            (Err(why), ShieldAsk::Allow(id)) => {
                log(&format!("shield: not started ({why})"));
                Out::with_quick(QuickOut::AllowRefused(id))
            }
            (Err(why), ShieldAsk::Toggle) => {
                log(&format!("shield: not started ({why})"));
                Out::default()
            }
        }
    }

    /// Before a panel is built: the view is fresh (a stale `failed` never shows) and, with no watch
    /// on the flag, the flag is read again (degraded mode: at each panel open).
    pub(crate) fn before_panel(&mut self, watched: bool, quick_open: bool, now: Instant) -> Out {
        if watched { Out::published() } else { self.readable(quick_open, now).1 }
    }

    /// The panel wants a read of the blocked devices (it opened on the detail, or the mode came on).
    pub(crate) fn panel_wants_read(&mut self, wanted: bool) -> Out {
        if wanted { self.list(ListFor::Detail) } else { Out::default() }
    }

    /// The panel's row `failed` ended: the model's cleared, the view republished.
    pub(crate) fn failed_due(&mut self, now: Instant) -> Out {
        self.model.due(now);
        Out::published()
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

/// A verb that started something: Done and its `Out` after what came before, or why not.
fn reply_started(conn: Conn, started: Result<Out, &'static str>, before: Out) -> Out {
    let (r, out) = match started {
        Ok(more) => (Reply::Done, before.then(more)),
        Err(why) => (refused(why), before),
    };
    reply_guarded(conn, &r);
    out
}

/// Why a start was refused: the fixed line and the reply.
fn refused(why: &'static str) -> Reply {
    log(&format!("shield: not started ({why})"));
    Reply::Error(why.into())
}

/// One picker's waiter once the read ended: nothing blocked is a notice, a list opens the picker.
/// One picker is open at a time: a second waiter's connection closes unanswered.
fn picker_answer(state: Option<bool>, result: Result<&Parsed, Reason>, pending: Pending) -> Out {
    match (state, result) {
        (Some(true), Ok(parsed)) if parsed.devices.is_empty() => {
            pending.reply(&Reply::Done);
            Out::noticed(NoticeKind::NothingBlocked)
        }
        (Some(true), Ok(parsed)) => {
            let (lines, ids) = picker(&parsed.devices);
            Out::with_picker(lines, ids, pending)
        }
        (Some(true), Err(_)) => {
            pending.reply(&Reply::Error("cannot list the blocked USB devices".into()));
            Out::default()
        }
        // The mode went off (or unreadable) while the list was read.
        (_, _) => {
            pending.reply(&refused(ERR_OFF));
            Out::default()
        }
    }
}
