//! The wallpaper thread's scheduler: pure bookkeeping, no thread and no clock; one decode at a time.
//!
//! Never: log.
//! See: docs/features/wallpaper.md ("How it is built")

pub(super) mod intent;
pub(super) mod purpose;
pub(super) mod view;

use crate::features::wallpaper::job::intent::Intent;
use crate::features::wallpaper::job::purpose::Purpose;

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

#[cfg(test)]
mod tests;
