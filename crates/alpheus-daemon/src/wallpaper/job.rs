//! The wallpaper thread's scheduler: pure bookkeeping, no thread and no clock.
//!
//! At most one decode runs at a time. A `Set` supersedes the running one (its generation goes
//! stale: its frames are dropped) and replaces whatever is queued; a `Refresh` (the same name for
//! outputs that lack it) never supersedes and never replaces a queued `Set`. No log here.
//!
//! See: docs/superpowers/specs/2026-12-03-wallpaper-drawn-design.md.

use super::decode::Size;

/// What a decode is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A new choice: `then` runs and the name is saved when it succeeds, as asked.
    Set { run_then: bool, remember: bool },
    /// The chosen name again, for the sizes that lack it (an output added or resized).
    Refresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub name: Box<str>,
    pub purpose: Purpose,
}

struct Running {
    generation: u64,
    intent: Intent,
    stale: bool,
}

/// The scheduler's state: the running thread's generation and the one queued intent.
#[derive(Default)]
pub struct Job {
    generation: u64,
    running: Option<Running>,
    queued: Option<Intent>,
}

impl Job {
    /// Some((generation, intent)): start a thread now. None: one runs; `intent` is queued.
    /// A Set supersedes the running one (its generation goes stale) and replaces any queued
    /// intent; a Refresh never supersedes and never replaces a queued Set.
    pub fn ask(&mut self, intent: Intent) -> Option<(u64, Intent)> {
        let Some(running) = self.running.as_mut() else {
            return Some(self.start(intent));
        };
        match intent.purpose {
            Purpose::Set { .. } => {
                running.stale = true;
                self.queued = Some(intent);
            }
            Purpose::Refresh => {
                if !matches!(self.queued, Some(Intent { purpose: Purpose::Set { .. }, .. })) {
                    self.queued = Some(intent);
                }
            }
        }
        None
    }

    /// Whether a thread runs (a queued intent only exists behind one): the name shown is not settled yet.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Whether `generation` is the running thread's and no Set has superseded it.
    pub fn is_current(&self, generation: u64) -> bool {
        self.running.as_ref().is_some_and(|r| r.generation == generation && !r.stale)
    }

    /// The thread of `generation` ended: the intent it carried when still current, and the
    /// queued one to start now (with its new generation).
    pub fn ended(&mut self, generation: u64) -> (Option<Intent>, Option<(u64, Intent)>) {
        if self.running.as_ref().is_none_or(|r| r.generation != generation) {
            return (None, None);
        }
        let done = self.running.take().and_then(|r| (!r.stale).then_some(r.intent));
        let next = self.queued.take().map(|intent| self.start(intent));
        (done, next)
    }

    fn start(&mut self, intent: Intent) -> (u64, Intent) {
        self.generation += 1;
        self.running = Some(Running { generation: self.generation, intent: intent.clone(), stale: false });
        (self.generation, intent)
    }
}

/// One backdrop as the scheduler sees it: its configured physical size (None until the compositor
/// has configured it) and what it shows (the physical size drawn and the name).
pub struct View<'a> {
    pub size: Option<Size>,
    pub shown: Option<(Size, &'a str)>,
}

/// The distinct physical sizes of configured backdrops not already showing `name` at their size,
/// in the order of `backdrops`.
pub fn missing_sizes(backdrops: &[View], name: &str) -> Vec<Size> {
    let mut sizes = Vec::new();
    for view in backdrops {
        let Some(size) = view.size else { continue };
        if view.shown == Some((size, name)) || sizes.contains(&size) {
            continue;
        }
        sizes.push(size);
    }
    sizes
}

/// The sizes `purpose` asks for: a Set every configured size (the file may have changed under
/// the name already shown), a Refresh only the sizes that lack `name`.
pub fn sizes_to_paint(purpose: Purpose, backdrops: &[View], name: &str) -> Vec<Size> {
    match purpose {
        Purpose::Set { .. } => missing_sizes(backdrops, ""),
        Purpose::Refresh => missing_sizes(backdrops, name),
    }
}

/// Whether a configured backdrop calls for a Refresh. With a name shown: some size lacks it. With
/// none yet: while a decode runs or waits (a Refresh queued behind it reads the name at its start
/// and ends at once when nothing is missing), so an output configured during the first set of a
/// session is not left on the colour.
pub fn refresh_wanted(last: Option<&str>, backdrops: &[View], busy: bool) -> bool {
    match last {
        Some(name) => !missing_sizes(backdrops, name).is_empty(),
        None => busy && backdrops.iter().any(|v| v.size.is_some()),
    }
}

/// The intent that puts the screens back on `last` after a current Set was refused: an earlier,
/// superseded Set may have painted some outputs with an image that never became the chosen one.
pub fn repair(purpose: Purpose, ok: bool, last: Option<&str>) -> Option<Intent> {
    match (purpose, ok, last) {
        (Purpose::Set { .. }, false, Some(name)) => Some(Intent { name: name.into(), purpose: Purpose::Refresh }),
        _ => None,
    }
}

/// The backdrops (by index) to put back on the colour after a current Set was refused with no
/// name ever chosen: a superseded Set may have painted some of them, and `repair` has no name to
/// paint again.
pub fn stranded(purpose: Purpose, ok: bool, last: Option<&str>, backdrops: &[View]) -> Vec<usize> {
    match (purpose, ok, last) {
        (Purpose::Set { .. }, false, None) => backdrops.iter().enumerate().filter(|(_, v)| v.shown.is_some()).map(|(i, _)| i).collect(),
        _ => Vec::new(),
    }
}

/// What a finished intent leads to: (save the name, run `then`).
pub fn after(purpose: Purpose, ok: bool) -> (bool, bool) {
    match purpose {
        Purpose::Set { run_then, remember } => (ok && remember, ok && run_then),
        Purpose::Refresh => (false, false),
    }
}

#[cfg(test)]
mod tests;
