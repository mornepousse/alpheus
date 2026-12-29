//! What Shield mode answered, carried out by the root.
//!
//! Its transitions are `ShieldApp`'s (`features/shield/app/leaf.rs`) and each answers one `Out`,
//! mapped here by `map_shield`, the one
//! `App` method of the feature in this folder. The dispatch sites call the leaf's field.
//!
//! Never: put a decision of the mode here (it is in the leaf); start a worker but through
//! `start_worker`; run anything but the argv the user configured.
//!
//! See: docs/features/shield.md, docs/ARCHITECTURE.md ("Leaves").

use crate::features::auto::AutoApp;
use crate::features::quick::Out as QuickOut;
use crate::features::shield::{Out as ShieldOut, ShieldApp, Step};
use crate::shell::guard::guarded;
use crate::shell::popup::popup_body::PopupBody;
use crate::startup::mail::Mail;
use crate::wayland::App;
use alpheus_common::exec::argv::Argv;
use alpheus_shield::shield::{ERR_NOT_CONFIGURED, Edge, Job, ShieldMail, spawn_job};
use std::time::Instant;

/// Auto's order to switch Shield, asked of Shield (`None`: Shield is not configured): its `Out` goes
/// to `map_shield`, a refusal goes back to the machine as a command that could not start (a busy slot
/// is judged again later, any other refusal is not tried again on that connection). The one path of
/// `map_auto` and of the tests that drive the machine against the real model.
pub(crate) fn ask_shield(shield: Option<&mut ShieldApp>, auto: &mut AutoApp, on: bool) -> Option<ShieldOut> {
    let answer = shield.map_or(Err(ERR_NOT_CONFIGURED), |s| s.switch(on));
    answer.map_err(|e| auto.shield_started(Err(e))).ok()
}

impl App {
    /// Carries out what a Shield transition answered: the steps of its `Out` in their fixed order,
    /// each under its own guard (a panic loses that step, never the others). A worker that could not
    /// start is told to the loop as a failed report, never run inside this call.
    pub(crate) fn map_shield(&mut self, out: ShieldOut) {
        for step in out.steps() {
            guarded("shield step", || match step {
                Step::Spawn(job, generation, argv) => {
                    if !start_worker(self.mail.clone(), self.exec.clone(), job, generation, argv) {
                        self.mail.iter().for_each(|tx| drop(tx.send(Mail::Shield(ShieldMail::worker_failed(job, generation)))));
                    }
                }
                Step::Quick(q) => {
                    let (view, now) = (self.bar.shield, Instant::now());
                    if let Some(PopupBody::Quick(p)) = self.popup.body_mut()
                        && p.shield.told(view, q, now)
                    {
                        self.map_quick(QuickOut::Refresh);
                    }
                }
                Step::AutoRefused => self.auto.shield_refused(),
                Step::Notice(kind) => self.shield_notice(kind),
                Step::Hooks(on) => self.hooks_shield(on),
                Step::Publish => {
                    let view = self.shield.as_ref().and_then(|sh| sh.published(self.bar.shield, Instant::now()));
                    // An open panel shows the row and the detail: repainted, and its reads follow the mode.
                    if let Some(view) = view {
                        (self.bar.shield, self.dirty) = (Some(view), true);
                        self.map_quick(QuickOut::Refresh);
                    }
                }
                Step::Timer => {
                    let Some(sh) = self.shield.as_mut() else { return };
                    sh.sync_timer(self.loop_handle.as_ref(), |app: &mut App, now| {
                        let quick = app.popup.quick().is_some();
                        let Some(out) = app.shield.as_mut().map(|sh| sh.tick(quick, now)) else { return };
                        app.map_shield(out);
                    });
                }
                Step::Auto(edge) => {
                    let state = self.shield.as_ref().and_then(|s| s.model.state());
                    let orders = self.auto.shield_moved(edge.map(|e| e == Edge::On), state);
                    if !orders.is_empty() {
                        self.map_auto(orders);
                    }
                }
                Step::Picker { lines, ids, pending } => {
                    let qh = self.qh.clone();
                    self.launcher_open_picker(&qh, lines, ids, pending);
                }
            });
        }
    }
}

/// Starts one worker for a job, if the loop's mail channel exists; false when no worker could start.
fn start_worker(
    mail: Option<smithay_client_toolkit::reexports::calloop::channel::Sender<Mail>>,
    exec: std::sync::Arc<dyn alpheus_common::exec::executor::Executor>,
    job: Job,
    generation: u64,
    argv: Argv,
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
    use crate::watch::watches::Watches;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn the_flag_counts_as_watched_only_when_the_theme_watch_armed_its_target() {
        // The dispatch sites read `watch.is_some_and(|w| w.shield_armed())`: derived from the live watch.
        let watched = |w: Option<&Watches>| w.is_some_and(|w| w.shield_armed());
        assert!(!watched(None), "no theme watch at all");
        let theme = TempPath::dir("shield-app-watched-theme");
        let without = Watches::start(theme.as_ref(), None).unwrap();
        assert!(!watched(Some(&without)), "a watch with no flag target");
        let flags = TempPath::dir("shield-app-watched-flag");
        let flag = flags.as_ref().join("on");
        let with = Watches::start(theme.as_ref(), Some(flag.as_path())).unwrap();
        assert!(watched(Some(&with)), "a watch whose flag target armed");
    }

    #[test]
    fn a_worker_starts_only_when_the_loops_mail_channel_exists() {
        use alpheus_common::exec::fake::FakeExecutor;
        let exec: std::sync::Arc<dyn alpheus_common::exec::executor::Executor> = std::sync::Arc::new(FakeExecutor::new());
        assert!(!start_worker(None, exec.clone(), Job::List, 0, Argv::fixed(&["usbguard"])), "no channel, no worker");
        let (tx, _rx) = smithay_client_toolkit::reexports::calloop::channel::channel::<Mail>();
        assert!(start_worker(Some(tx), exec, Job::List, 0, Argv::fixed(&["usbguard"])));
    }
}
