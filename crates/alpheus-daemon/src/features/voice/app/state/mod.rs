//! What the Voice page chose, kept: the answer to `voice-settings`, the effect of `voice-set`, and
//! the pill's speed saved when its reading ends.
//!
//! Never: write while the held value is the one asked for, log a name, a value or a path (the
//! failures are fixed words), or read the file (`app.rs` reads it once, at the start).

use super::{VoiceApp, log};
use crate::features::voice::Speed;
use crate::features::voice::settings::{self, Change};
use alpheus_base::state_file;
use alpheus_common::launcher_ipc::{Reply, VoiceSet};
use alpheus_common::wire;
use std::io::ErrorKind;
use std::path::PathBuf;

impl VoiceApp {
    /// The body of `voice-settings`.
    pub(super) fn settings_reply(&self) -> Reply {
        let lexicon: Option<PathBuf> = alpheus_common::toggle_state::expand(&self.config.lexicon, &|k| std::env::var_os(k));
        match wire::voice::encode(&settings::body(&self.config, &self.held, lexicon.as_deref())) {
            Ok(text) => Reply::Voice(text),
            Err(_) => Reply::Error("voice failed".into()),
        }
    }

    /// `voice-set`: the held values changed and written when they differ; a reset or a
    /// speed also rebases the reading going (if any), so its end does not write the pill's older step over
    /// the last explicit choice.
    pub(super) fn set(&mut self, to: &VoiceSet) -> Reply {
        match settings::set(&mut self.held, &self.config, to) {
            Err(why) => Reply::Error(why.into()),
            Ok(change) => {
                if matches!(to, VoiceSet::Reset | VoiceSet::Speed(_)) {
                    self.reading.iter_mut().for_each(|r| r.rebase());
                }
                self.persist(change);
                Reply::Done
            }
        }
    }

    /// The pill's speed, kept at the end of its reading.
    pub(super) fn save_speed(&mut self, speed: Speed) {
        self.held.speed = Some(speed);
        self.held.stale = false;
        self.persist(Change::Write);
    }

    /// What `change` asks of the file. A failure is logged by its kind in a fixed word; the choice
    /// holds for this run.
    fn persist(&self, change: Change) {
        match change {
            Change::Nothing => {}
            Change::Write => {
                let voice = self.held.voice.and_then(|i| self.config.voices.get(usize::from(i))).map(|v| v.name.as_str());
                let text = settings::print(self.held.speed, voice);
                if let Err(e) = state_file::save_voice(&self.state_dir, &text) {
                    match e.kind() {
                        ErrorKind::PermissionDenied => log("voice: state not saved (refused)"),
                        _ => log("voice: state not saved (io)"),
                    }
                }
            }
            Change::Remove => {
                if let Err(e) = state_file::remove_voice(&self.state_dir) {
                    match e.kind() {
                        ErrorKind::PermissionDenied => log("voice: state not removed (refused)"),
                        _ => log("voice: state not removed (io)"),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
