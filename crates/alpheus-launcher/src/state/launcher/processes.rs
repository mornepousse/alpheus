//! The kill list: the sampled rows, the question about one process and the signal's outcome.

use super::*;

impl Launcher {
    /// The kill list's second sample: the rows replaced and sorted, the highlighted process still
    /// highlighted (by its pid, not its place: the sort moves it) whether or not the user moved,
    /// because a hasty Enter must hit the process that was shown. A question stays with its pid.
    pub fn set_procs(&mut self, rows: Vec<ProcRow>) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.procs = rows;
        self.proc_marks.clear();
        self.rank();
        match kept {
            Some(id) => {
                if let Some(at) = self.results.iter().position(|h| self.identity(h.source).as_ref() == Some(&id)) {
                    self.selected = at;
                } else {
                    // The highlighted process is gone from the new read: nothing is selected,
                    // rather than whatever row slid into its place.
                    self.proc_lost = true;
                    self.selected = self.selected.min(self.results.len().saturating_sub(1));
                }
            }
            None if self.proc_lost => self.selected = self.selected.min(self.results.len().saturating_sub(1)),
            None => self.selected = 0,
        }
        // A question about a process that is no longer listed is over.
        if let Some(((pid, start), _)) = self.proc_ask
            && !self.procs.iter().any(|p| p.pid == pid && p.start == start)
        {
            self.proc_ask = None;
        }
        self.keep_visible();
    }

    /// Whether no row is selected in the kill list (the selected process went): the view draws no highlight.
    pub fn selection_lost(&self) -> bool {
        self.proc_lost
    }

    /// The last signal sent to `pid` in this list, shown on its row until the next read.
    pub fn proc_mark(&self, pid: i32) -> Option<Sig> {
        self.proc_marks.iter().find(|(p, _)| *p == pid).map(|(_, sig)| *sig)
    }

    /// Whether a force kill is being asked (the view draws it on the row and the help line).
    pub fn proc_question(&self) -> bool {
        self.proc_ask.is_some()
    }

    /// The process (pid and start time) the force-kill question is about.
    pub fn proc_question_key(&self) -> Option<(i32, u64)> {
        self.proc_ask.map(|(key, _)| key)
    }

    /// When the question stops being one: None without a question.
    pub fn processes_deadline(&self) -> Option<Instant> {
        self.proc_ask.map(|(_, until)| until)
    }

    /// The question's three seconds are up at `now`: true when it just went (its row is redrawn).
    pub fn processes_expire(&mut self, now: Instant) -> bool {
        confirm::expire(&mut self.proc_ask, now)
    }

    /// What the signal did, said in the box (never in a log): a process that went or is gone leaves
    /// the list; one that refused stays. The text names the process, which the box may; a
    /// notification or a log line never does.
    pub fn signal_result(&mut self, pid: i32, sig: Sig, result: Result<(), SignalError>) {
        let Some(at) = self.procs.iter().position(|p| p.pid == pid) else { return };
        let name = self.procs[at].name.clone();
        self.message = Some(match (result, sig) {
            (Ok(()), Sig::Term) => format!("asked {name} to quit"),
            (Ok(()), Sig::Kill) => format!("killed {name}"),
            (Err(SignalError::Gone), _) => format!("{name}: already gone"),
            (Err(SignalError::Denied), _) => format!("{name}: not allowed"),
            (Err(SignalError::Reused), _) => format!("{name}: pid reused, nothing sent"),
            (Err(SignalError::Other), _) => format!("{name}: could not signal"),
        });
        match result {
            // The row stays, marked: removing it would slide the next process under the
            // highlight, and a process that ignored the quit request must stay reachable.
            Ok(()) => {
                self.proc_marks.retain(|(p, _)| *p != pid);
                self.proc_marks.push((pid, sig));
            }
            // A process that is gone, or that the pid no longer names, leaves the list; if it was the
            // selected one nothing is selected after it.
            Err(SignalError::Gone | SignalError::Reused) => {
                let was_selected = self.selected_proc().is_some_and(|(p, _)| p == pid);
                self.procs.remove(at);
                self.rank();
                if was_selected {
                    self.proc_lost = true;
                }
                self.selected = self.selected.min(self.results.len().saturating_sub(1));
                self.keep_visible();
            }
            Err(SignalError::Denied | SignalError::Other) => {}
        }
        if self.proc_ask.is_some_and(|((asked, _), _)| asked == pid) {
            self.proc_ask = None;
        }
    }

    /// The selected kill-list row's pid and start time.
    fn selected_proc(&self) -> Option<(i32, u64)> {
        let Some(Source::Proc(i)) = self.selected_hit().map(|h| h.source) else { return None };
        let row = self.procs.get(i)?;
        Some((row.pid, row.start))
    }

    /// Whether the force-kill question for this process (pid and start time) is pending at `now`.
    fn proc_pending(&self, key: (i32, u64), now: Instant) -> bool {
        matches!(self.proc_ask, Some((asked, until)) if asked == key && now < until)
    }

    /// Whether a key at `now` falls inside `CONFIRM_AFTER` of the last signal sent.
    fn proc_just_signalled(&self, now: Instant) -> bool {
        self.proc_signalled_at.is_some_and(|at| now.saturating_duration_since(at) < confirm::CONFIRM_AFTER)
    }

    /// The kill list's Enter: with the force-kill question pending for this process, a second
    /// Enter from 0.4 s on (and within 3 s) kills (`confirm::ask`'s rule, as the power menu);
    /// otherwise it asks the process to quit. A question about another process, or a key within
    /// 0.4 s of a signal, does nothing.
    pub(super) fn proc_enter(&mut self) -> Outcome {
        let Some((pid, start)) = self.selected_proc() else { return Outcome::Nothing };
        let now = self.at.unwrap_or_else(Instant::now);
        if self.proc_just_signalled(now) {
            return Outcome::Nothing;
        }
        if self.proc_pending((pid, start), now) {
            return match confirm::ask(&mut self.proc_ask, (pid, start), now) {
                confirm::ConfirmStep::Run => {
                    self.proc_signalled_at = Some(now);
                    Outcome::Signal { pid, start, sig: Sig::Kill }
                }
                confirm::ConfirmStep::Wait | confirm::ConfirmStep::Ask => Outcome::Nothing,
            };
        }
        if matches!(self.proc_ask, Some((_, until)) if now < until) {
            return Outcome::Nothing;
        }
        self.proc_ask = None;
        self.proc_signalled_at = Some(now);
        Outcome::Signal { pid, start, sig: Sig::Term }
    }

    /// The kill list's Ctrl+Enter: asks "Enter again to force kill"; it never confirms (a second
    /// Ctrl+Enter leaves the question as it is, it neither confirms nor restarts it).
    pub(super) fn proc_force_ask(&mut self) -> Outcome {
        let Some(key) = self.selected_proc() else { return Outcome::Nothing };
        let now = self.at.unwrap_or_else(Instant::now);
        if self.proc_just_signalled(now) || self.proc_pending(key, now) {
            return Outcome::Nothing;
        }
        let _ = confirm::ask(&mut self.proc_ask, key, now);
        Outcome::Asked
    }
}
