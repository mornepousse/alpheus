//! Captures: the daemon takes screenshots natively; this file is the pure flow (`plan`, `Flow`,
//! `Finish`, `notice`) and the files beside it are the pipeline.
//!
//! Never: hold anything at rest; read a clock, a file or the environment, start anything or log
//! here (the glue does); notify a cancel, or a success that did not happen; log a path, a geometry
//! or an output name.
//! See: docs/features/captures.md, docs/decisions.md

mod stage;

use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::scope::Scope;
use crate::steps::finish::Finish;
use crate::steps::notice::Notice;
use crate::steps::pick_answer::PickAnswer;
use crate::steps::selector_answer::SelectorAnswer;
use crate::steps::step::Step;
use crate::steps::tool_end::ToolEnd;
use stage::Stage;

/// How long a frame may take: past it the capture fails and the slot is free again.
pub const GRAB_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

/// One capture at a time, from its verb to its end.
#[derive(Debug, Default)]
pub struct Flow {
    stage: Stage,
    job: Option<Job>,
    /// The capture in progress, or the last one once it ended: what its notice says.
    last: Job,
    /// Counts the captures begun: an answer carries the one it was asked for, so a late answer of a
    /// capture that has ended is never taken for the next one's.
    generation: u64,
}

impl Flow {
    pub fn is_busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// Whether a frame has been asked and is awaited.
    pub fn waits_for_frame(&self) -> bool {
        self.stage == Stage::Grabbing
    }

    /// The notice for a verb ignored because the annotation editor is open: that run lasts as long as
    /// the user keeps it, so a silent ignore would look like a dead key. None in any other stage.
    pub fn ignored_notice(&self) -> Option<Notice> {
        (self.stage == Stage::Tool && self.last.goal == Goal::Annotate).then(|| Notice {
            summary: "Screenshot",
            body: "Ignored: annotation in progress".to_string(),
            critical: false,
        })
    }

    /// The scope of the capture in progress, or of the last one, kept once it ended.
    pub fn scope(&self) -> Scope {
        self.last.scope
    }

    /// The capture in progress, or the last one, kept once it ended: what its notice says.
    pub fn last_job(&self) -> Job {
        self.last
    }

    /// The capture in progress.
    pub fn job(&self) -> Option<Job> {
        self.job
    }

    /// The number of the capture in progress (or the last one): what each answer must carry.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// A capture is asked for: None while another runs (the second is ignored). Every scope waits
    /// for the compositor before its frame (`Step::Settle`): a whole screen may be asked right as a
    /// menu closes.
    pub fn begin(&mut self, job: Job) -> Option<Step> {
        if self.is_busy() {
            return None;
        }
        self.job = Some(job);
        self.last = job;
        self.generation += 1;
        Some(match job.scope {
            Scope::Area => {
                self.stage = Stage::Selecting;
                Step::Select
            }
            // The picker shows the whole output, frozen: its frame is the whole screen's.
            Scope::Screen | Scope::Pick => {
                self.stage = Stage::Settling(None);
                Step::Settle
            }
        })
    }

    /// The selector answered. A cancel is silent; a selector that failed ends the capture as a
    /// failure. `generation` is the capture that opened the selector: the answer of an earlier
    /// capture's selector (one left open when the glue reset its capture, then replaced by the
    /// next capture's) is none of this one's business.
    pub fn selected(&mut self, generation: u64, answer: SelectorAnswer) -> Step {
        if self.stage != Stage::Selecting || generation != self.generation {
            return Step::Nothing;
        }
        match answer {
            SelectorAnswer::Area(area) => {
                self.stage = Stage::Settling(Some(area));
                Step::Settle
            }
            SelectorAnswer::Cancelled => self.end(Finish::Cancelled),
            SelectorAnswer::Failed => self.end(Finish::CaptureFailed),
        }
    }

    /// The compositor confirmed it has dealt with the removal: the frame may be asked, so the dim
    /// (or a closing menu) is never in it. A recording starts instead, and leaves the slot free: it
    /// runs beside the captures. `generation` is the capture the round trip was for.
    pub fn settled(&mut self, generation: u64) -> Step {
        let Stage::Settling(area) = self.stage else { return Step::Nothing };
        if generation != self.generation {
            return Step::Nothing;
        }
        if self.job.is_some_and(|j| j.goal == Goal::Record) {
            self.finished();
            return Step::Record(area);
        }
        self.stage = Stage::Grabbing;
        Step::Grab(area)
    }

    /// The frame of capture `generation` came (`true`) or did not. An answer of another capture is
    /// none of this one's.
    pub fn grabbed(&mut self, generation: u64, ok: bool) -> Step {
        if self.stage != Stage::Grabbing || generation != self.generation {
            return Step::Nothing;
        }
        if !ok {
            return self.end(Finish::CaptureFailed);
        }
        if self.job.is_some_and(|j| j.scope == Scope::Pick) {
            self.stage = Stage::Picking;
            Step::Pick
        } else {
            self.stage = Stage::Encoding;
            Step::Encode
        }
    }

    /// The colour picker answered for capture `generation`: a colour goes to the worker to be copied,
    /// a cancel is silent, a picker that failed ends the capture as a failure. An answer of another
    /// capture's picker is none of this one's.
    pub fn picked(&mut self, generation: u64, answer: PickAnswer) -> Step {
        if self.stage != Stage::Picking || generation != self.generation {
            return Step::Nothing;
        }
        match answer {
            PickAnswer::Colour(rgb) => {
                self.stage = Stage::Encoding;
                Step::Copy(rgb)
            }
            PickAnswer::Cancelled => self.end(Finish::Cancelled),
            PickAnswer::Failed => self.end(Finish::CaptureFailed),
        }
    }

    /// The frame of capture `generation` did not come within `GRAB_LIMIT`: it fails, if it still
    /// waits for it.
    pub fn grab_expired(&mut self, generation: u64) -> Step {
        if self.stage != Stage::Grabbing || generation != self.generation {
            return Step::Nothing;
        }
        self.end(Finish::CaptureFailed)
    }

    /// The worker's result for capture `generation`: the capture is over, unless the worker only
    /// wrote the image an external tool now opens (`Prepared`). An ending of another capture (a
    /// worker left running when the glue reset its capture) is none of this one's.
    pub fn delivered(&mut self, generation: u64, finish: Finish) -> Step {
        if self.stage != Stage::Encoding || generation != self.generation {
            return Step::Nothing;
        }
        if finish != Finish::Prepared {
            return self.end(finish);
        }
        match self.job.map(|j| j.goal) {
            Some(Goal::Annotate | Goal::Ocr) => {
                self.stage = Stage::Tool;
                Step::RunTool
            }
            // A worker that prepared an image no tool asked for: nothing can follow it.
            _ => self.end(Finish::CaptureFailed),
        }
    }

    /// The external tool of capture `generation` ended: its image or its text goes to the worker to
    /// be copied, an exit with no output is a silent cancel, a failure is critical. An end of
    /// another capture's tool is none of this one's.
    pub fn tool_ended(&mut self, generation: u64, end: ToolEnd) -> Step {
        if self.stage != Stage::Tool || generation != self.generation {
            return Step::Nothing;
        }
        match end {
            ToolEnd::Annotated => {
                self.stage = Stage::Encoding;
                Step::CopyAnnotated
            }
            ToolEnd::Text(text) => {
                self.stage = Stage::Encoding;
                Step::CopyText(text)
            }
            ToolEnd::Cancelled => self.end(Finish::Cancelled),
            ToolEnd::Failed => self.end(Finish::ToolFailed),
        }
    }

    /// Back to rest, whatever the stage.
    pub fn finished(&mut self) {
        self.stage = Stage::Idle;
        self.job = None;
    }

    fn end(&mut self, finish: Finish) -> Step {
        self.finished();
        Step::Finish(finish)
    }
}

#[cfg(test)]
mod tests;
