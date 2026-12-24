//! The lock's two timers: the minute boundary of the clock and the deadline of a message or a check.

use super::*;

impl App {
    pub(super) fn clock_now(&mut self) {
        let (t, _) = LocalTime::now();
        self.time = clock::format("%H:%M", &t);
        self.date = date::line(&t, &self.names);
    }

    /// Creates the minute timer, arms it and watches it: the locker's only wake-up at rest.
    pub(super) fn minute_watch(&mut self) {
        let timer = match MinuteTimer::new() {
            Ok(t) => t,
            Err(e) => {
                log(&format!("minute timer: {e}; the clock will not advance"));
                return;
            }
        };
        let fd = match timer.fd().try_clone() {
            Ok(fd) => fd,
            Err(e) => {
                log(&format!("minute timer: cannot watch it: {e}; the clock will not advance"));
                return;
            }
        };
        self.minute = Some(timer);
        let inserted = self.handle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, _, app: &mut App| {
            app.minute_fire();
            Ok(PostAction::Continue)
        });
        if let Err(e) = inserted {
            log(&format!("minute timer: cannot watch it: {}", e.error));
        }
        self.minute_arm();
    }

    fn minute_arm(&self) {
        let secs = alpheus_common::local_time::unix_secs() as i64;
        if let Some(Err(e)) = self.minute.as_ref().map(|t| t.arm(secs)) {
            log(&format!("minute timer: {e}"));
        }
    }

    /// The minute turned, or the wall clock was stepped (a resume): read the time again, repaint every
    /// output, wait for the next boundary.
    fn minute_fire(&mut self) {
        if self.minute.as_ref().map(MinuteTimer::read) == Some(Tick::Nothing) {
            return;
        }
        // The content only: the background and the positions are unchanged.
        self.clock_now();
        for i in 0..self.surfaces.len() {
            self.paint_content(i);
        }
        self.minute_arm();
    }

    /// Arms the one timer at the earlier of the message's end and the check's deadline.
    pub(super) fn deadline_sync(&mut self) {
        let deadline = match (self.field.deadline(), self.children.deadline()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let handle = self.handle.clone();
        self.deadline.sync(&handle, deadline, App::deadline_fire);
    }

    fn deadline_fire(app: &mut App, now: Instant) {
        app.deadline.fired();
        let expiry = app.children.expire(now);
        if expiry != Expiry::Pending {
            // The hung child was killed: its watch goes with it (its EOF is no news), never an unlock.
            if let Some(token) = app.link_token.take() {
                app.handle.remove(token);
            }
            if expiry == Expiry::SpareTookOver {
                log("authentication check timed out: the spare takes over");
                app.field.abandoned();
                app.watch_link();
            } else {
                log("authentication check timed out: no child left; the session stays locked");
                app.field.unavailable();
            }
            app.repaint_field();
        }
        if app.field.expire(now) {
            app.repaint_field();
        }
        app.deadline_sync();
    }
}
