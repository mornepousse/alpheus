//! Tests of the plan of each verb (`plan.rs`): which verb does what, and what is refused.

use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::plan::{Plan, plan};
use crate::request::refusal::Refusal;
use crate::request::scope::Scope;
use crate::request::tools::Tools;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;

fn job(scope: Scope, goal: Goal) -> Job {
    Job { scope, goal }
}

/// Every external tool named, as the defaults do.
const EVERY_TOOL: Tools = Tools { annotate: true, ocr: true, record: true };

#[test]
fn each_verb_is_planned_and_a_tool_set_to_nothing_refuses_its_verb() {
    let planned = |v| plan(v, true, EVERY_TOOL);
    assert_eq!(planned(CaptureVerb::Full), Plan::Capture(job(Scope::Screen, Goal::Copy)));
    assert_eq!(planned(CaptureVerb::Area), Plan::Capture(job(Scope::Area, Goal::Copy)));
    assert_eq!(planned(CaptureVerb::AreaSave), Plan::Capture(job(Scope::Area, Goal::Save)));
    assert_eq!(planned(CaptureVerb::Annotate), Plan::Capture(job(Scope::Area, Goal::Annotate)));
    assert_eq!(planned(CaptureVerb::Ocr), Plan::Capture(job(Scope::Area, Goal::Ocr)));
    assert_eq!(planned(CaptureVerb::Record), Plan::Capture(job(Scope::Screen, Goal::Record)));
    assert_eq!(planned(CaptureVerb::RecordArea), Plan::Capture(job(Scope::Area, Goal::Record)));
    assert_eq!(planned(CaptureVerb::Stop), Plan::Stop);
    assert_eq!(planned(CaptureVerb::Select), Plan::Select);
    // Each key set to `[]` refuses its own verbs, and only those.
    let none = Tools::default();
    for (v, tools) in [
        (CaptureVerb::Annotate, Tools { annotate: false, ..EVERY_TOOL }),
        (CaptureVerb::Ocr, Tools { ocr: false, ..EVERY_TOOL }),
        (CaptureVerb::Record, Tools { record: false, ..EVERY_TOOL }),
        (CaptureVerb::RecordArea, Tools { record: false, ..EVERY_TOOL }),
    ] {
        assert_eq!(plan(v, true, tools), Plan::Refuse(Refusal::NoTool), "{v:?}");
    }
    assert_eq!(plan(CaptureVerb::Annotate, true, Tools { annotate: true, ..none }), planned(CaptureVerb::Annotate));
    for v in [CaptureVerb::Full, CaptureVerb::Area, CaptureVerb::AreaSave, CaptureVerb::Pick, CaptureVerb::Stop] {
        assert_eq!(plan(v, true, none), planned(v), "{v:?} needs no tool");
    }
}

#[test]
fn no_screencopy_refuses_every_capture_but_not_the_debug_selector_nor_a_stop() {
    for v in CaptureVerb::ALL {
        let expected = match v {
            CaptureVerb::Select => Plan::Select,
            CaptureVerb::Stop => Plan::Stop,
            _ => Plan::Refuse(Refusal::NoScreencopy),
        };
        assert_eq!(plan(v, false, EVERY_TOOL), expected, "{v:?}");
    }
    assert!(Refusal::NoScreencopy.text().contains("screencopy"));
    let texts = [Refusal::NoScreencopy.text(), Refusal::NoTool.text(), Refusal::NotRecording.text()];
    assert!(texts.iter().all(|t| texts.iter().filter(|u| *u == t).count() == 1), "{texts:?}");
}
