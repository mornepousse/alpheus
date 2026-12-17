//! The Tools rows that reach what a key reaches: the notification history, the Voice tab and the
//! read and dictate keys, and the full names of the control center's tabs.

use super::*;
use alpheus_common::launcher_ipc::{DictateVerb, PopupVerb, ReadVerb, Request};

fn builtin(id: &str) -> &'static Builtin {
    BUILTINS.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("no built-in {id}"))
}

fn shows(id: &str, c: &Context) -> bool {
    shown(builtin(id), c)
}

#[test]
fn notifications_entry_follows_the_module() {
    let b = builtin("notifications");
    assert_eq!((b.label, b.description), ("Notifications", "Open the notification history"));
    assert_eq!(b.action, BuiltinAction::Popup(PopupVerb::Notifications));
    assert_eq!(b.action.request(), Some(Request::Popup(PopupVerb::Notifications)));
    assert!(!shows("notifications", &Context::default()));
    assert!(shows("notifications", &Context { notifications: true, ..Context::default() }));
}

#[test]
fn voice_tab_entry_is_always_shown() {
    let b = builtin("tab.voice");
    assert_eq!((b.label, b.description), ("Voice", "Open the control center's Voice tab"));
    assert_eq!(b.tab_slug(), Some("voice"));
    for (tts, stt) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(shows("tab.voice", &Context { tts, stt, ..Context::default() }), "{tts} {stt}");
    }
}

#[test]
fn read_and_dictate_follow_tts_and_stt() {
    for (tts, stt) in [(false, false), (true, false), (false, true), (true, true)] {
        let c = Context { tts, stt, ..Context::default() };
        assert_eq!(shows("voice.read", &c), tts, "read with tts {tts}, stt {stt}");
        assert_eq!(shows("voice.dictate", &c), stt, "dictate with tts {tts}, stt {stt}");
    }
    assert_eq!((builtin("voice.read").label, builtin("voice.read").description), ("Read selection", "Read the selected text aloud"));
    assert_eq!((builtin("voice.dictate").label, builtin("voice.dictate").description), ("Dictate", "Turn your speech into text"));
}

#[test]
fn voice_entries_replay_their_verbs() {
    assert_eq!(builtin("voice.read").action.request(), Some(Request::Read(ReadVerb::Selection)));
    assert_eq!(builtin("voice.dictate").action.request(), Some(Request::Dictate(DictateVerb::Toggle)));
    // The other built-ins replay no wire request from here.
    assert_eq!(builtin("notes").action.request(), None);
    assert_eq!(builtin("tab.home").action.request(), None);
}

#[test]
fn tab_entries_use_full_tab_names() {
    let appearance = builtin("tab.appearance");
    assert_eq!((appearance.label, appearance.description), ("Appearance", "Open the control center's Appearance tab"));
    let diagnostics = builtin("tab.diagnostics");
    assert_eq!(diagnostics.label, "Diagnostics");
    assert!(
        diagnostics.description.contains("Diagnostics") && !diagnostics.description.contains("Diag tab"),
        "{}",
        diagnostics.description
    );
}

#[test]
fn schedule_power_off_label() {
    let b = builtin("shutdown");
    assert_eq!(b.label, "Schedule power off");
    assert_eq!(b.action, BuiltinAction::Shutdown, "the id and the action stay");
}
