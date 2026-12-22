//! What Shield mode answered, carried out by the root: its transitions are `ShieldApp`'s
//! (`features/shield/app/leaf.rs`) and each answers a list of `Out`s, run here in order.
//!
//! Never: put a decision of the mode here (it is in the leaf); start a worker but through
//! `shield_spawn`; run anything but the argv the user configured.
//!
//! See: docs/features/shield.md, docs/ARCHITECTURE.md ("Leaves").

use crate::features::shield::app::{Ctx, Out, ShieldApp};
use crate::features::shield::run::spawn_job;
use crate::features::shield::{ERR_NOT_CONFIGURED, ERR_OFF, Edge, Job, ShieldMail};
use crate::log::write as log;
use crate::shell::popup::PopupBody;
use crate::shell::socket::Conn;
use crate::shell::socket::glue::reply_guarded;
use crate::startup::Mail;
use crate::wayland::App;
use alpheus_common::launcher_ipc::{Reply, Request};
use std::time::Instant;

impl App {
    /// Runs one of the mode's transitions with what it reads, then what it answered; None when
    /// Shield is not configured.
    fn shield_step<R>(&mut self, step: impl FnOnce(&mut ShieldApp, Ctx) -> (R, Vec<Out>)) -> Option<R> {
        let watched = flag_is_watched(self.theme.watch.as_ref());
        let ctx = Ctx { watched, quick_open: self.popup.quick().is_some(), now: Instant::now() };
        let (r, outs) = step(self.shield.as_mut()?, ctx);
        self.shield_out(outs);
        Some(r)
    }

    /// The flag read once and the model seeded, once the watch is armed.
    pub(crate) fn shield_start(&mut self) {
        self.shield_step(|sh, _| ((), sh.start()));
    }

    /// The flag's directory reported a change, or a re-read is due.
    pub(crate) fn shield_readable(&mut self) -> Option<Edge> {
        self.shield_step(|sh, ctx| sh.readable(ctx)).flatten()
    }

    /// Starts the switch to `target` (the other state than the one known): Err says why not.
    pub(crate) fn shield_switch(&mut self, target: bool) -> Result<(), &'static str> {
        let started = self.shield_step(|sh, _| match sh.switch(target) {
            Ok(outs) => (Ok(()), outs),
            Err(why) => (Err(why), Vec::new()),
        });
        started.unwrap_or(Err(ERR_NOT_CONFIGURED))
    }

    /// A worker's report (the loop's mail).
    pub(crate) fn shield_mail(&mut self, m: ShieldMail) {
        self.shield_step(|sh, ctx| ((), sh.mail(m, ctx)));
    }

    /// The timer fired (the callback `shield_timer_sync` gives it).
    fn shield_tick(app: &mut App, _: Instant) {
        app.shield_step(|sh, ctx| ((), sh.tick(ctx)));
    }

    /// A verb from the launcher socket (`shell/socket/glue/mod.rs`).
    pub(crate) fn shield_verb(&mut self, request: &Request, conn: Conn) {
        let known = matches!(request, Request::Shield(_) | Request::ShieldDevices | Request::ShieldAllowId(_));
        if !known || self.shield.is_none() {
            let why = if known { ERR_NOT_CONFIGURED } else { "not a shield request" };
            return reply_guarded(conn, &Reply::Error(why.into()));
        }
        self.shield_step(|sh, ctx| ((), sh.verb(request, conn, ctx)));
    }

    /// The picker's answer (`launcher/surface/open.rs`): a chosen device is allowed.
    pub(crate) fn shield_picked(&mut self, ids: &[(u32, String)], reply: Reply) -> Reply {
        let answer = self.shield_step(|sh, ctx| sh.picked(ids, reply, ctx.now));
        answer.unwrap_or_else(|| {
            log(&format!("shield: not started ({ERR_OFF})"));
            Reply::Error(ERR_OFF.into())
        })
    }

    /// What the quick panel's Shield row asks (`quick_action` in `quick/app/mod.rs`).
    pub(crate) fn shield_ask(&mut self, ask: crate::features::quick::shield::ShieldAsk) {
        let view = self.bar.shield;
        self.shield_step(|sh, ctx| ((), sh.ask(ask, view, ctx.now)));
    }

    /// Before a panel is built.
    pub(crate) fn shield_before_panel(&mut self) {
        self.shield_step(|sh, ctx| ((), sh.before_panel(ctx)));
    }

    /// The panel wants a read of the blocked devices (it opened on the detail, or the mode came on).
    pub(crate) fn shield_panel_sync(&mut self) {
        let wanted = match self.popup.body_mut() {
            Some(PopupBody::Quick(q)) => std::mem::take(&mut q.shield.read_wanted),
            _ => false,
        };
        self.shield_step(|sh, _| ((), sh.panel_wants_read(wanted)));
    }

    /// The panel's row `failed` ended.
    pub(crate) fn shield_failed_due(&mut self, now: Instant) {
        self.shield_step(|sh, _| ((), sh.failed_due(now)));
    }

    /// `Bar.shield` follows the model; a change marks the bar dirty.
    pub(crate) fn shield_publish(&mut self) {
        let Some(sh) = self.shield.as_ref() else { return };
        let view = sh.model.view(&sh.config, Instant::now());
        if self.bar.shield != Some(view) {
            self.bar.shield = Some(view);
            self.dirty = true;
            // An open panel shows the row and the detail: repainted, and its reads follow the mode.
            self.quick_refresh();
        }
    }

    /// Carries out what a transition answered, in order.
    fn shield_out(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Publish => self.shield_publish(),
                Out::Timer => self.shield_timer_sync(),
                Out::Notice(kind) => self.shield_notice(kind),
                Out::Hooks(on) => self.hooks_shield(on),
                Out::Auto(edge) => self.shield_tell_auto(edge),
                Out::AutoRefused => self.auto.shield_refused(),
                Out::Spawn(job, generation, argv) => self.shield_spawn(job, generation, argv),
                Out::QuickListed(result) => self.shield_panel_listed(result),
                Out::QuickAllowDone { id, failed } => self.shield_panel_allow_done(id, failed),
                Out::QuickAllowRefused(id) => self.shield_panel_allow_refused(id),
                Out::Picker { lines, ids, pending } => self.shield_open_picker(lines, ids, pending),
            }
        }
    }

    /// The timer follows the model: armed while a switch waits, removed otherwise.
    fn shield_timer_sync(&mut self) {
        let Some(sh) = self.shield.as_mut() else { return };
        sh.sync_timer(self.loop_handle.as_ref(), App::shield_tick);
    }

    /// Tells automatic Shield what the flag did (`edge`) and what Shield's state is now, then runs
    /// what it orders (`auto_run`).
    fn shield_tell_auto(&mut self, edge: Option<Edge>) {
        let state = self.shield.as_ref().and_then(|s| s.model.state());
        let orders = self.auto.shield_moved(edge.map(|e| e == Edge::On), state);
        if !orders.is_empty() {
            self.auto_run(orders);
        }
    }

    /// One worker for one job; its report comes back as `Mail::Shield`. A thread that cannot start
    /// reports itself failed, so no slot stays held.
    fn shield_spawn(&mut self, job: Job, generation: u64, argv: Vec<String>) {
        if !start_worker(self.mail.clone(), self.exec.clone(), job, generation, argv) {
            self.shield_mail(ShieldMail::worker_failed(job, generation));
        }
    }

    /// A read's result for the open detail (dropped when it waits for none).
    fn shield_panel_listed(&mut self, result: Result<Vec<crate::features::shield::usb::UsbDevice>, ()>) {
        let Some(view) = self.bar.shield else { return };
        if let Some(PopupBody::Quick(q)) = self.popup.body_mut() {
            q.shield.set_listing(&view, result);
        }
        self.quick_refresh();
    }

    /// An `allow` ended: its tag goes (`failed` on a failure), the list read again after a success.
    fn shield_panel_allow_done(&mut self, id: u32, failed: bool) {
        if let Some(PopupBody::Quick(q)) = self.popup.body_mut() {
            q.shield.allow_done(id, failed, Instant::now());
            if !failed && q.shield.open {
                q.shield.read_wanted = true;
            }
        }
        self.quick_refresh();
    }

    /// The panel's `allow` was refused at once: its tag goes.
    fn shield_panel_allow_refused(&mut self, id: u32) {
        if let Some(PopupBody::Quick(q)) = self.popup.body_mut() {
            q.shield.allow_done(id, false, Instant::now());
        }
    }

    /// The picker of blocked devices opens for the waiting client.
    fn shield_open_picker(&mut self, lines: Vec<String>, ids: Vec<(u32, String)>, pending: crate::shell::socket::Pending) {
        let qh = self.qh.clone();
        self.launcher_open_picker(&qh, lines, ids, pending);
    }
}

/// Whether the flag's directory is watched, given the theme watch (None when it could not start):
/// derived from the live watch, so a rearm that failed or a descriptor shared with the theme's (the
/// target dropped) makes the degraded re-reads happen. Without a watch the flag is re-read after
/// each command alpheus runs, at each panel open and at a switch's deadline, never on a timer.
fn flag_is_watched(watches: Option<&crate::watch::Watches>) -> bool {
    watches.is_some_and(|w| w.shield_armed())
}

/// Starts one worker for a job, if the loop's mail channel exists; false when no worker could start.
fn start_worker(
    mail: Option<smithay_client_toolkit::reexports::calloop::channel::Sender<Mail>>,
    exec: std::sync::Arc<dyn alpheus_common::exec::Executor>,
    job: Job,
    generation: u64,
    argv: Vec<String>,
) -> bool {
    match mail {
        // The worker's handle is dropped inside: it ends on its own once it has reported.
        Some(tx) => spawn_job(exec, job, generation, argv, move |m| {
            // A closed channel means the loop has gone: nobody is left to hear the report.
            let _ = tx.send(Mail::Shield(m));
        })
        .is_ok(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watch::Watches;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn the_flag_counts_as_watched_only_when_the_theme_watch_armed_its_target() {
        assert!(!flag_is_watched(None), "no theme watch at all");
        let theme = TempPath::dir("shield-app-watched-theme");
        let without = Watches::start(theme.as_ref(), None).unwrap();
        assert!(!flag_is_watched(Some(&without)), "a watch with no flag target");
        let flags = TempPath::dir("shield-app-watched-flag");
        let flag = flags.as_ref().join("on");
        let with = Watches::start(theme.as_ref(), Some(flag.as_path())).unwrap();
        assert!(flag_is_watched(Some(&with)), "a watch whose flag target armed");
    }

    #[test]
    fn a_worker_starts_only_when_the_loops_mail_channel_exists() {
        use alpheus_common::exec::fake::FakeExecutor;
        let exec: std::sync::Arc<dyn alpheus_common::exec::Executor> = std::sync::Arc::new(FakeExecutor::new());
        assert!(!start_worker(None, exec.clone(), Job::List, 0, vec!["usbguard".into()]), "no channel, no worker");
        let (tx, _rx) = smithay_client_toolkit::reexports::calloop::channel::channel::<Mail>();
        assert!(start_worker(Some(tx), exec, Job::List, 0, vec!["usbguard".into()]));
    }
}
