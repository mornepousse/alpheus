//! `Plan`, what a verb asks for, and the plan of each verb.
//!
//! Never: read a clock, a file or the environment, start anything or log.
//! See: docs/features/captures.md

use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::refusal::Refusal;
use crate::request::scope::Scope;
use crate::request::tools::Tools;

/// What a verb asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Capture(Job),
    /// The debug verb: the selector alone, nothing captured.
    Select,
    /// End the recording.
    Stop,
    Refuse(Refusal),
}

/// The plan of `verb`. Without screencopy every capture is refused; only the debug selector, which
/// captures nothing, and `stop`, which ends what runs, still go on. A verb whose tool `tools` does
/// not name is refused.
pub fn plan(verb: alpheus_common::launcher_ipc::verbs::capture::CaptureVerb, has_screencopy: bool, tools: Tools) -> Plan {
    use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb as V;
    match verb {
        V::Select => return Plan::Select,
        V::Stop => return Plan::Stop,
        _ if !has_screencopy => return Plan::Refuse(Refusal::NoScreencopy),
        _ => {}
    }
    let (scope, goal, named) = match verb {
        V::Full => (Scope::Screen, Goal::Copy, true),
        V::Area => (Scope::Area, Goal::Copy, true),
        V::AreaSave => (Scope::Area, Goal::Save, true),
        V::Pick => (Scope::Pick, Goal::Copy, true),
        V::Annotate => (Scope::Area, Goal::Annotate, tools.annotate),
        V::Ocr => (Scope::Area, Goal::Ocr, tools.ocr),
        V::Record => (Scope::Screen, Goal::Record, tools.record),
        V::RecordArea => (Scope::Area, Goal::Record, tools.record),
        // Answered above.
        V::Select => return Plan::Select,
        V::Stop => return Plan::Stop,
    };
    if !named {
        return Plan::Refuse(Refusal::NoTool);
    }
    Plan::Capture(Job { scope, goal })
}
