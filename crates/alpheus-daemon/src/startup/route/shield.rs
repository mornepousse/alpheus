//! What Shield mode answered, carried out by the root: its transitions are `ShieldApp`'s
//! (`features/shield/app/leaf.rs`) and each answers one `Out`, mapped here by `map_shield`, the one
//! `App` method of the feature in this folder. The dispatch sites call the leaf's field.
//!
//! Never: put a decision of the mode here (it is in the leaf); start a worker but through
//! `start_worker`; run anything but the argv the user configured.
//!
//! See: docs/features/shield.md, docs/ARCHITECTURE.md ("Leaves").

use crate::features::shield::{Edge, Job, Out as ShieldOut, ShieldMail, Step, spawn_job};
use crate::shell::guard::guarded;
use crate::shell::popup::PopupBody;
use crate::startup::Mail;
use crate::wayland::App;
use std::time::Instant;

impl App {
    /// Lends the Shield leaf to `f` (nothing runs without one) and maps its answer: how another
    /// feature asks Shield without naming the leaf's field.
    pub(crate) fn with_shield(&mut self, f: impl FnOnce(&mut crate::features::shield::ShieldApp) -> ShieldOut) {
        if let Some(out) = self.shield.as_mut().map(f) {
            self.map_shield(out);
        }
    }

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
                        self.quick_refresh();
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
                        self.quick_refresh();
                    }
                }
                Step::Timer => {
                    let Some(sh) = self.shield.as_mut() else { return };
                    sh.sync_timer(self.loop_handle.as_ref(), |app: &mut App, now| {
                        let quick = app.popup.quick().is_some();
                        let out = app.shield.as_mut().map(|sh| sh.tick(quick, now));
                        out.into_iter().for_each(|out| app.map_shield(out));
                    });
                }
                Step::Auto(edge) => {
                    let state = self.shield.as_ref().and_then(|s| s.model.state());
                    let orders = self.auto.shield_moved(edge.map(|e| e == Edge::On), state);
                    if !orders.is_empty() {
                        self.auto_run(orders);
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
        let exec: std::sync::Arc<dyn alpheus_common::exec::Executor> = std::sync::Arc::new(FakeExecutor::new());
        assert!(!start_worker(None, exec.clone(), Job::List, 0, vec!["usbguard".into()]), "no channel, no worker");
        let (tx, _rx) = smithay_client_toolkit::reexports::calloop::channel::channel::<Mail>();
        assert!(start_worker(Some(tx), exec, Job::List, 0, vec!["usbguard".into()]));
    }
}
