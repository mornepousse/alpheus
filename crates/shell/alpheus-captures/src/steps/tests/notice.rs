//! Tests of the notice an ending gives (`notice.rs`): what it says, and that only a failure is critical.

use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::scope::Scope;
use crate::steps::finish::Finish;
use crate::steps::notice::notice;

fn job(scope: Scope, goal: Goal) -> Job {
    Job { scope, goal }
}

#[test]
fn copy_failure_reads_copy_failed() {
    assert_eq!(notice(&Finish::CopyFailed(None), job(Scope::Screen, Goal::Copy)).unwrap().body, "Copy failed");
}

#[test]
fn save_failure_reads_save_failed() {
    assert_eq!(notice(&Finish::SaveFailed(None), job(Scope::Screen, Goal::Copy)).unwrap().body, "Save failed");
}

#[test]
fn the_notices_say_what_happened_and_only_a_success_is_a_calm_one() {
    let n = |f: Finish| notice(&f, job(Scope::Screen, Goal::Copy)).unwrap();
    let copied = n(Finish::Copied(Scope::Screen));
    assert_eq!((copied.summary, copied.body.as_str(), copied.critical), ("Screenshot", "Screen copied", false));
    assert_eq!(n(Finish::Copied(Scope::Area)).body, "Area copied");
    let saved = n(Finish::Saved("20261104-090507.png".into()));
    assert_eq!((saved.summary, saved.body.as_str(), saved.critical), ("Screenshot", "Saved: 20261104-090507.png", false));
    for failure in [Finish::CaptureFailed, Finish::CopyFailed(None), Finish::SaveFailed(None)] {
        let f = n(failure.clone());
        assert!(f.critical, "{failure:?} is critical");
        assert!(!failure.touches_the_clipboard(), "{failure:?} leaves the clipboard alone");
    }
    assert_eq!(notice(&Finish::Cancelled, job(Scope::Area, Goal::Copy)), None);
    assert!(Finish::Copied(Scope::Area).touches_the_clipboard());
    assert!(!Finish::Saved("x.png".into()).touches_the_clipboard());
}

#[test]
fn a_recording_notice_names_its_file_and_a_failed_one_is_critical() {
    let record = job(Scope::Screen, Goal::Record);
    let saved = notice(&Finish::Recorded("screenrecord-20261125-101500.mp4".into()), record).unwrap();
    assert_eq!(
        (saved.summary, saved.body.as_str(), saved.critical),
        ("Screen recording", "Recording saved: screenrecord-20261125-101500.mp4", false)
    );
    let failed = notice(&Finish::RecordFailed, job(Scope::Area, Goal::Record)).unwrap();
    assert_eq!((failed.summary, failed.body.as_str(), failed.critical), ("Screen recording", "Recording failed", true));
    assert!(!Finish::Recorded("x.mp4".into()).touches_the_clipboard());
}
