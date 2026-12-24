//! The Tools menu's reader on `App`: jobs handed to its thread, what it mails back, the question's timer.

use super::*;

impl App {
    /// The generation of the open launcher, when one is open.
    fn tools_current(&self) -> Option<u64> {
        // `map` because clippy rejects the plain `match` here: None when no launcher is open.
        self.launcher.as_ref().map(|open| open.generation)
    }

    /// Hands `job` (for the open launcher) to the reader: started now, or waiting its turn.
    pub(crate) fn tools_offer(&mut self, job: Job) {
        let Some(generation) = self.tools_current() else { return };
        let current = Some(generation);
        let next = self.tools.scheduler.offer(generation, job, current);
        self.tools_start(next);
    }

    /// Starts `next` on the reader thread; a start that fails frees the slot and tries the next.
    fn tools_start(&mut self, mut next: Option<(u64, Job)>) {
        while let Some((generation, job)) = next.take() {
            let failed = match self.mail.clone() {
                Some(tx) => {
                    let exec = self.exec.clone();
                    let preempt = self.tools.scheduler.preempt.clone();
                    let (entry, token) = match &job {
                        Job::Choices { entry, token, .. } | Job::Folder { entry, token, .. } => (Some(*entry), *token),
                        Job::States(..) => (None, 0),
                    };
                    match read::spawn::spawn_job(job, exec, preempt, move |e| {
                        let _ = tx.send(match e {
                            JobEvent::State { entry, state } => Mail::ToolState { generation, entry, state },
                            JobEvent::StatesDone { unread, counts } => Mail::ToolStatesDone { generation, unread, counts },
                            JobEvent::Choices { entry, token, lines, failed } => {
                                Mail::ToolChoices { generation, token, entry, lines, failed }
                            }
                        });
                    }) {
                        Ok(()) => None,
                        Err(_) => Some((entry, token)),
                    }
                }
                None => Some((None, 0)),
            };
            let Some((entry, token)) = failed else { return };
            log("tools read failed");
            if let Some(entry) = entry {
                self.tools_adopt_choices(generation, token, entry, Vec::new(), true);
            }
            next = self.tools.scheduler.finished(self.tools_current());
        }
    }

    /// One entry's state, from the reader: the open launcher with that generation shows its switch.
    pub(crate) fn tools_state(&mut self, generation: u64, entry: usize, state: Option<bool>) {
        self.launcher_guarded("tools state", move |app| {
            let Some(open) = app.launcher.as_mut().filter(|o| o.generation == generation) else { return };
            open.model.adopt_state(entry, state);
            app.launcher_redraw();
        });
    }

    /// The states read is over: what it left unread waits behind a choices read, and the slot is free.
    pub(crate) fn tools_states_done(&mut self, generation: u64, unread: Vec<StateJob>, counts: Counts) {
        let current = self.tools_current();
        self.tools.scheduler.resume(generation, unread, counts, current);
        let next = self.tools.scheduler.finished(current);
        self.tools_start(next);
    }

    /// A `choices_cmd`'s lines, adopted only by the open launcher whose generation and token match;
    /// the slot is free either way.
    pub(crate) fn tools_choices(&mut self, generation: u64, token: u64, entry: usize, lines: Vec<String>, failed: bool) {
        self.tools_adopt_choices(generation, token, entry, lines, failed);
        let next = self.tools.scheduler.finished(self.tools_current());
        self.tools_start(next);
    }

    fn tools_adopt_choices(&mut self, generation: u64, token: u64, entry: usize, lines: Vec<String>, failed: bool) {
        self.launcher_guarded("tools choices", move |app| {
            let Some(open) = app.launcher.as_mut().filter(|o| o.generation == generation) else { return };
            if open.model.adopt_choices(entry, token, lines, failed) {
                app.launcher_redraw();
            }
        });
    }

    /// The timer follows the pending question's end; none without one.
    pub(crate) fn tools_timer_sync(&mut self) {
        // None when no launcher is open, or the open one has no question pending.
        let at = self.launcher.as_ref().and_then(|o| o.model.tools_deadline());
        self.tools.timer.sync_opt(self.loop_handle.as_ref(), at, App::tools_tick);
    }

    /// The menu is gone: a running states read stops after its entry.
    pub(crate) fn tools_reads_stop(&self) {
        self.tools.scheduler.stop();
    }
}
