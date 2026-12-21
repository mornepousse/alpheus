//! Dictation, the model: what a key press, a cap, a cancel and each child's end ask for. Pure: the
//! wiring (`app/dictate/mod.rs`) starts the children and carries out each `DAct`.
//!
//! One thing at a time: record, transcribe, then type or copy. The text goes by standard input
//! only, never an argv, a log or a note.
//!
//! Never:
//! - lose a transcript silently: a text that cannot be typed is copied, or the pill says there was
//!   nothing to copy with;
//! - leave a private file behind: every end of the run asks `RemoveFiles`.

use super::Note;
use alpheus_common::exec::MAX_INPUT;
use alpheus_common::launcher_ipc::wipe;
use std::time::Duration;

/// `text` trimmed, every line break and run of whitespace one space: a dictated line break would
/// press Enter in a chat box. Every other control character (ESC, DEL, C0, C1) is dropped: the
/// typer must never be handed a terminal or key sequence.
pub fn flatten(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        let start = out.len();
        if start > 0 {
            out.push(' ');
        }
        out.extend(word.chars().filter(|c| !c.is_control()));
        if out.len() == start + usize::from(start > 0) {
            out.truncate(start);
        }
    }
    out
}

/// How long a recorder is given to finish its file after the stop key; past it, it is ended and
/// what it wrote is read (as `captures`' `STOP_LIMIT`).
pub const STOP_LIMIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Stopping,
    Transcribing,
    Typing,
    Copying,
}

/// What the copy command is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copy {
    /// Up to one page, on a pipe.
    Bytes(String),
    /// Over a page: written to `dictation.txt` first, which the command reads.
    File(String),
}

/// What the wiring does next, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DAct {
    Record,
    ArmCap(Duration),
    Interrupt,
    /// The deadline of `STOP_LIMIT`, armed with the interrupt.
    ArmStop(Duration),
    EndRecorder,
    Transcribe,
    EndRecogniser,
    Type(String),
    Copy(Copy),
    RemoveFiles,
    Note(Note),
    Failed,
    Clear,
}

/// What can end a text's way to the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ends {
    pub can_type: bool,
    pub can_copy: bool,
}

/// What the pill shows of a dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictView {
    Recording,
    Transcribing,
}

#[derive(Debug)]
pub struct Dictation {
    phase: Phase,
    max: Duration,
}

impl Dictation {
    pub fn new(max: Duration) -> Dictation {
        Dictation { phase: Phase::Idle, max }
    }

    /// The limit of the recordings that start from now on; the one in progress keeps its own.
    pub fn set_max(&mut self, max: Duration) {
        self.max = max;
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The microphone is open or its recording is being read (not the typing or copy after).
    pub fn running(&self) -> bool {
        matches!(self.phase, Phase::Recording | Phase::Stopping | Phase::Transcribing)
    }

    pub fn recording(&self) -> bool {
        self.phase == Phase::Recording
    }

    pub fn view(&self) -> Option<DictView> {
        match self.phase {
            Phase::Idle => None,
            Phase::Recording | Phase::Stopping => Some(DictView::Recording),
            Phase::Transcribing | Phase::Typing | Phase::Copying => Some(DictView::Transcribing),
        }
    }

    /// The key: starts a recording, or stops it; nothing else.
    pub fn key(&mut self) -> Vec<DAct> {
        match self.phase {
            Phase::Idle => {
                self.phase = Phase::Recording;
                vec![DAct::Record, DAct::ArmCap(self.max)]
            }
            Phase::Recording => {
                self.phase = Phase::Stopping;
                vec![DAct::Interrupt, DAct::ArmStop(STOP_LIMIT)]
            }
            _ => Vec::new(),
        }
    }

    /// `max_seconds` passed: the same as the key, while recording.
    pub fn cap_reached(&mut self) -> Vec<DAct> {
        if self.phase == Phase::Recording { self.key() } else { Vec::new() }
    }

    /// The recorder has not exited `STOP_LIMIT` after the stop: it is ended, and what it wrote is
    /// read (`wav_written`) as if it had ended itself.
    pub fn stop_limit_reached(&mut self, wav_written: bool) -> Vec<DAct> {
        if self.phase != Phase::Stopping {
            return Vec::new();
        }
        let mut acts = vec![DAct::EndRecorder];
        acts.extend(self.recorder_ended(wav_written));
        acts
    }

    /// Stop and throw the recording away.
    pub fn cancel(&mut self) -> Vec<DAct> {
        let end = match self.phase {
            Phase::Recording | Phase::Stopping => DAct::EndRecorder,
            Phase::Transcribing => DAct::EndRecogniser,
            _ => return Vec::new(),
        };
        self.phase = Phase::Idle;
        vec![end, DAct::RemoveFiles, DAct::Clear]
    }

    /// A child that could not be watched, or any failure the wiring finds: the files go, the
    /// notice says so.
    pub fn fail(&mut self) -> Vec<DAct> {
        self.phase = Phase::Idle;
        vec![DAct::RemoveFiles, DAct::Failed]
    }

    /// The recorder ended. `wav_written`: its file holds something.
    pub fn recorder_ended(&mut self, wav_written: bool) -> Vec<DAct> {
        match self.phase {
            Phase::Stopping if wav_written => {
                self.phase = Phase::Transcribing;
                vec![DAct::Transcribe]
            }
            Phase::Recording | Phase::Stopping => self.fail(),
            _ => Vec::new(),
        }
    }

    /// The recogniser ended with `code` and printed `text` (None: unreadable or past its cap).
    pub fn recogniser_ended(&mut self, code: Option<i32>, text: Option<String>, ends: &Ends) -> Vec<DAct> {
        if self.phase != Phase::Transcribing {
            return Vec::new();
        }
        let Some(mut raw) = text else { return self.fail() };
        let mut text = flatten(&raw);
        wipe(&mut raw);
        if code != Some(0) {
            wipe(&mut text);
            return self.fail();
        }
        let mut acts = vec![DAct::RemoveFiles];
        if text.is_empty() {
            self.phase = Phase::Idle;
            acts.push(DAct::Note(Note::NothingHeard));
        } else if text.len() > MAX_INPUT || !ends.can_type {
            acts.extend(self.copy(text, ends));
        } else {
            self.phase = Phase::Typing;
            acts.push(DAct::Type(text));
        }
        acts
    }

    /// The typer ended; one that could not start is `typer_ended(false, ..)`.
    pub fn typer_ended(&mut self, ok: bool, mut text: String, ends: &Ends) -> Vec<DAct> {
        if self.phase != Phase::Typing {
            return Vec::new();
        }
        if ok {
            self.phase = Phase::Idle;
            wipe(&mut text);
            return vec![DAct::Clear];
        }
        let mut acts = vec![DAct::RemoveFiles];
        acts.extend(self.copy(text, ends));
        acts
    }

    /// The copy command ended; one that could not start is `copy_ended(false)`.
    pub fn copy_ended(&mut self, ok: bool) -> Vec<DAct> {
        if self.phase != Phase::Copying {
            return Vec::new();
        }
        self.phase = Phase::Idle;
        vec![DAct::RemoveFiles, if ok { DAct::Note(Note::CopiedPasteIt) } else { DAct::Failed }]
    }

    /// The copy fallback: the text copied (through a file when over a page), or dropped with the
    /// pill saying there is nothing to copy with.
    fn copy(&mut self, mut text: String, ends: &Ends) -> Vec<DAct> {
        if !ends.can_copy {
            self.phase = Phase::Idle;
            wipe(&mut text);
            return vec![DAct::Note(Note::NothingToCopyWith)];
        }
        self.phase = Phase::Copying;
        vec![DAct::Copy(if text.len() > MAX_INPUT { Copy::File(text) } else { Copy::Bytes(text) })]
    }
}

#[cfg(test)]
mod tests;
