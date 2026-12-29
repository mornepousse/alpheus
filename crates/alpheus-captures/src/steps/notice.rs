//! `Notice`, the notice an ending gives.
//!
//! Never: notify a cancel, or a success that did not happen; hold the recognised text.
//! See: docs/features/captures.md

use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::scope::Scope;
use crate::steps::cause::Cause;
use crate::steps::finish::Finish;

/// A notice to show: app `alpheus`, the summary `Screenshot`, `Colour picker`, `Text from area` or
/// `Screen recording`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub summary: &'static str,
    pub body: String,
    pub critical: bool,
}

impl Notice {
    /// The notice of a copy or a save that failed, saying why when that is known.
    pub fn because(mut self, finish: &Finish, why: Option<Cause>) -> Notice {
        if let (Finish::CopyFailed | Finish::SaveFailed, Some(why)) = (finish, why) {
            self.body = why.words().to_string();
        }
        self
    }
}

/// The notice an ending of capture `job` gives: none for a cancel, a calm one for a success, a
/// critical one for each failure (docs/decisions.md, "A capture never touches the clipboard unless
/// it succeeded"). Its summary is `Colour picker` for a pick, `Text from area` for a text
/// recognition and `Screen recording` for a recording, failures included, else `Screenshot`. The
/// recognised text is never in it.
pub fn notice(finish: &Finish, job: Job) -> Option<Notice> {
    let (body, critical) = match finish {
        // `Prepared` is a step, not an ending: it never reaches the user.
        Finish::Cancelled | Finish::Prepared => return None,
        Finish::Copied(Scope::Area) => ("Area copied".to_string(), false),
        // A pick ends as `Picked`, with its value: a copied image is the screen's or an area's.
        Finish::Copied(_) => ("Screen copied".to_string(), false),
        Finish::Picked(value) => (format!("Copied: {value}"), false),
        Finish::Saved(name) => (format!("Saved: {name}"), false),
        Finish::Annotated => ("Annotated image copied".to_string(), false),
        Finish::TextCopied => ("Text copied".to_string(), false),
        Finish::Recorded(name) => (format!("Recording saved: {name}"), false),
        Finish::CaptureFailed => ("Capture failed".to_string(), true),
        Finish::CopyFailed => ("Copy failed".to_string(), true),
        Finish::SaveFailed => ("Save failed".to_string(), true),
        Finish::ToolFailed if job.goal == Goal::Ocr => ("Text recognition failed".to_string(), true),
        Finish::ToolFailed => ("Annotation failed".to_string(), true),
        Finish::RecordFailed => ("Recording failed".to_string(), true),
    };
    let summary = match (job.scope, job.goal) {
        (Scope::Pick, _) => "Colour picker",
        (_, Goal::Ocr) => "Text from area",
        (_, Goal::Record) => "Screen recording",
        _ => "Screenshot",
    };
    Some(Notice { summary, body, critical })
}
