//! The tests of the clipboard's glue on `App`: episodes, edits, verbs, the guard and the read.

use crate::features::clipboard::app::{NOT_AVAILABLE, episodes_end};
use crate::features::clipboard::destroy::{Destroy, DestroyOnDrop};
use crate::features::clipboard::history_edit::{apply_edit, copy_entry, verb_reply};
use crate::features::clipboard::reading::read_once;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_launcher::state::ClipEdit;
use alpheus_launcher_kit::clipboard::history::History;
use alpheus_launcher_kit::clipboard::offer::ReadBuffer;
use alpheus_launcher_kit::clipboard::offer::step::Step;
use alpheus_launcher_kit::clipboard::offer::verdict::{Verdict, verdict};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, Mode, PostAction};
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::Duration;

struct ReadTestState {
    buffer: ReadBuffer,
    step: Option<Step>,
    wakes: u32,
}

#[test]
fn a_refused_read_does_not_end_the_error_episodes() {
    let (mut t, mut f) = (true, true);
    episodes_end(false, &mut t, &mut f);
    assert!(t && f, "a blank or oversize text proves nothing");
    episodes_end(true, &mut t, &mut f);
    assert!(!t && !f);
}

#[test]
fn own_offer_is_never_read() {
    use alpheus_launcher_kit::clipboard::offer::{mime::own_offer_types, skip::Skip};
    let types: Vec<&str> = own_offer_types().collect();
    assert_eq!(verdict(types.iter().copied(), false), Verdict::Skip(Skip::Own));
    assert_eq!(types.last().copied(), Some(alpheus_launcher_kit::clipboard::offer::mime::MARKER), "the marker is offered last");
    assert!(types.contains(&"text/plain;charset=utf-8"), "the text types are offered");
}

#[test]
fn clipboard_edit_applies_pin_delete_clear() {
    use alpheus_launcher_kit::clipboard::history::pushed::Pushed;
    let mut h = History::default();
    let id = |p: Pushed| match p {
        Pushed::Added(id) => id,
        other => panic!("{other:?}"),
    };
    let a = id(h.push("one".into()));
    let b = id(h.push("two".into()));
    let c = id(h.push("three".into()));
    assert!(!apply_edit(&mut h, &ClipEdit::Pin(a)));
    assert!(h.rows().iter().find(|r| r.id == a).unwrap().pinned, "pinned");
    assert!(!apply_edit(&mut h, &ClipEdit::Delete(b)));
    assert_eq!(h.text_of(b), None, "deleted");
    assert!(apply_edit(&mut h, &ClipEdit::Clear), "a clear says so");
    assert_eq!(h.text_of(c), None, "the unpinned one went");
    assert_eq!(h.text_of(a), Some("one"), "the pin stays");
    assert!(!apply_edit(&mut h, &ClipEdit::Delete(999)), "a row already gone changes nothing");
    assert!(!apply_edit(&mut h, &ClipEdit::Pin(999)));
    assert!(!apply_edit(&mut h, &ClipEdit::Pin(a)));
    assert!(!h.rows()[0].pinned, "the second Pin unpins");
}

#[test]
fn a_failed_copy_does_not_reorder_the_history() {
    use alpheus_launcher_kit::clipboard::history::pushed::Pushed;
    let mut h = History::default();
    let Pushed::Added(old) = h.push("old".into()) else { panic!() };
    h.push("new".into());
    let order = |h: &History| h.rows().into_iter().map(|r| r.id).collect::<Vec<_>>();
    let before = order(&h);
    assert_eq!(copy_entry(&mut h, old, |_| false), Err(NOT_AVAILABLE.to_string()));
    assert_eq!(order(&h), before, "a failed copy leaves the order alone");
    let mut seen = String::new();
    assert_eq!(
        copy_entry(&mut h, old, |t| {
            seen = t.into();
            true
        }),
        Ok(())
    );
    assert_eq!(seen, "old");
    assert_eq!(order(&h)[0], old, "a successful one moves it to the front");
    assert_eq!(copy_entry(&mut h, 999, |_| panic!("no text, no copy")), Err("the entry is gone".to_string()));
}

#[test]
fn verbs_answer_by_availability() {
    let clear = Request::ClipboardClear;
    let off = "the clipboard history is off ([clipboard] enabled in bar.toml)";
    assert_eq!(verb_reply(false, None, &clear), (Reply::Error(off.into()), false));
    let mut history = History::default();
    assert_eq!(verb_reply(false, Some(&mut history), &clear).0, Reply::Error(off.into()), "off wins");
    let no_protocol = "the compositor offers no clipboard protocol (data-control)";
    assert_eq!(verb_reply(true, None, &clear), (Reply::Error(no_protocol.into()), false));

    history.push("one".into());
    history.push("two".into());
    let id = match history.push("kept".into()) {
        alpheus_launcher_kit::clipboard::history::pushed::Pushed::Added(id) => id,
        other => panic!("{other:?}"),
    };
    assert_eq!(history.toggle_pin(id), Ok(true));
    assert_eq!(verb_reply(true, Some(&mut history), &clear), (Reply::Done, true));
    assert_eq!(history.len(), 1, "the pinned entry stays");
    assert_eq!(history.text_of(id), Some("kept"));
}

struct Counting(std::rc::Rc<std::cell::Cell<u32>>);

impl Destroy for Counting {
    fn destroy(&self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn a_guarded_offer_is_destroyed_unless_consumed() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    drop(DestroyOnDrop::new(Counting(count.clone())));
    assert_eq!(count.get(), 1, "dropped: destroyed");
    let mut guard = DestroyOnDrop::new(Counting(count.clone()));
    let handed = guard.consume();
    drop(guard);
    assert_eq!(count.get(), 1, "consumed: left to its new owner");
    drop(handed);
}

#[test]
fn a_panic_destroys_the_guarded_offer() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let guard = DestroyOnDrop::new(Counting(count.clone()));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _guard = guard;
        std::panic::resume_unwind(Box::new("boom"));
    }));
    assert!(result.is_err());
    assert_eq!(count.get(), 1, "unwinding drops the guard");
}

#[test]
fn a_read_never_blocks_and_stops_at_the_cap() {
    let (reader, mut writer) = UnixStream::pair().expect("pair");
    reader.set_nonblocking(true).expect("nonblocking");
    let mut event_loop: EventLoop<ReadTestState> = EventLoop::try_new().expect("loop");
    let source = Generic::new(reader, Interest::READ, Mode::Level);
    event_loop
        .handle()
        .insert_source(source, |_, reader, state: &mut ReadTestState| {
            let mut stream: &UnixStream = reader.as_ref();
            state.wakes += 1;
            let step = read_once(&mut stream, &mut state.buffer);
            let stop = step != Step::Continue;
            state.step = Some(step);
            Ok(if stop { PostAction::Remove } else { PostAction::Continue })
        })
        .expect("insert");
    let mut state = ReadTestState { buffer: ReadBuffer::default(), step: None, wakes: 0 };

    // Nothing written yet: a dispatch returns at once instead of blocking.
    event_loop.dispatch(Duration::from_millis(0), &mut state).expect("loop turn");
    assert_eq!(state.wakes, 0);

    writer.write_all(&[b'a'; 2500]).expect("first half");
    event_loop.dispatch(Duration::from_millis(100), &mut state).expect("loop turn");
    assert_eq!(state.step, Some(Step::Continue));
    writer.write_all(&[b'a'; 2500]).expect("second half");
    for _ in 0..4 {
        event_loop.dispatch(Duration::from_millis(100), &mut state).expect("loop turn");
        if state.step == Some(Step::Stop) {
            break;
        }
    }
    assert_eq!(state.step, Some(Step::Stop));
    assert!(state.buffer.over());
    assert_eq!(std::mem::take(&mut state.buffer).finish(), None, "nothing stored");
}

#[test]
fn a_short_text_then_the_writer_closing_is_stored() {
    let (reader, mut writer) = UnixStream::pair().expect("pair");
    let mut buffer = ReadBuffer::default();
    writer.write_all(b"alpha").expect("write");
    let mut stream: &UnixStream = &reader;
    assert_eq!(read_once(&mut stream, &mut buffer), Step::Continue);
    drop(writer);
    assert_eq!(read_once(&mut stream, &mut buffer), Step::Stop);
    assert_eq!(buffer.finish().as_deref(), Some("alpha"));
}
