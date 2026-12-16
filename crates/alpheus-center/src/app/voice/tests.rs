//! Tests of the Voice tab's items and of the tab's place among the others.

use super::*;
use crate::app::action::Tab;
use crate::app::worker::Domain;
use alpheus_common::wire::voice::{FeedKind, SpeedPlace, VoiceFrom, VoicePick, VoiceSettings};

fn settings() -> VoiceSettings {
    VoiceSettings {
        feed: FeedKind::Lines,
        speed: 150,
        speed_saved: true,
        speed_at: SpeedPlace::Engine,
        voice: Some(VoicePick { index: 0, from: VoiceFrom::Saved }),
        lexicon: Some("/home/u/.config/alpheus/lexicon.txt".into()),
        voices: vec!["Alpha".into(), "Beta".into()],
    }
}

fn items_of(body: VoiceBody) -> Vec<Item> {
    items(&Loadable::Ready(body))
}

fn all(rows: &[VoiceItem]) -> Vec<Item> {
    rows.iter().copied().map(Item::Voice).collect()
}

#[test]
fn voice_items_follow_the_body() {
    use VoiceItem::*;
    let on = |f: fn(&mut VoiceSettings)| {
        let mut s = settings();
        f(&mut s);
        VoiceBody::On(s)
    };
    let cases: [(&str, VoiceBody, Vec<Item>); 5] = [
        ("off", VoiceBody::Off, vec![]),
        ("a fixed speed", on(|s| s.speed_at = SpeedPlace::Nowhere), all(&[Choice, Try, Edit, Reset])),
        ("no voices", on(|s| (s.voices.clear(), s.voice = None).1), all(&[Speed, Try, Edit, Reset])),
        ("no lexicon", on(|s| s.lexicon = None), all(&[Speed, Choice, Try, Reset])),
        ("everything", on(|_| {}), all(&[Speed, Choice, Try, Edit, Reset])),
    ];
    for (what, body, want) in cases {
        assert_eq!(items_of(body), want, "{what}");
    }
    for loading in [Loadable::Loading, Loadable::Failed("the alpheus daemon is not running".into())] {
        assert_eq!(items(&loading), vec![], "{loading:?}");
    }
}

#[test]
fn the_voice_tab_is_ninth_and_keyed_9() {
    assert_eq!(Tab::from_slug("voice"), Some(Tab::Voice));
    assert_eq!(Tab::from_slug("read"), Some(Tab::Voice));
    assert_eq!(Tab::from_slug("speech"), Some(Tab::Voice));
    assert_eq!(Tab::Voice.index(), 8);
    assert_eq!(Tab::ALL.last(), Some(&Tab::Voice));
    assert_eq!(crate::app::tab::digit(Tab::Voice.index()), Some("9"));
    assert_eq!(Tab::Voice.spec().refresh, None, "the page reads when shown and after a change, never on a period");
    assert_eq!(Tab::Voice.domains(), &[Domain::Voice]);
}

// ── The tab acts ────────────────────────────────────────────────────

use crate::app::foreground::Foreground;
use crate::app::testing::ready_app;
use crate::app::worker::{Op, Request, Update};
use crate::app::{App, Item};
use alpheus_common::backends::voice::testing::FakeVoice;
use alpheus_common::launcher_ipc::VoiceSet;
use std::ffi::OsString;
use std::time::Instant;

fn app_on(f: impl FnOnce(&mut VoiceSettings)) -> App {
    let mut s = settings();
    f(&mut s);
    let mut a = ready_app();
    a.go_tab(Tab::Voice, Instant::now());
    a.data.voice = Loadable::Ready(VoiceBody::On(s));
    a.take_requests();
    a
}

fn sent(a: &mut App) -> Vec<Request> {
    a.take_requests()
}

fn set(to: VoiceSet) -> Request {
    Request::Do(Op::VoiceSet(to))
}

fn env_of(visual: Option<&'static str>, editor: Option<&'static str>) -> impl Fn(&str) -> Option<OsString> {
    move |k| match k {
        "VISUAL" => visual.map(OsString::from),
        "EDITOR" => editor.map(OsString::from),
        _ => None,
    }
}

#[test]
fn speed_steps_send_one_set_each() {
    let mut a = app_on(|s| s.speed = 100);
    adjust(&mut a, true);
    adjust(&mut a, true);
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Speed(125)), set(VoiceSet::Speed(150))]);
    // The shown speed follows at once, as a saved one.
    let Some(VoiceBody::On(s)) = a.data.voice.ready() else { panic!("not on") };
    assert_eq!((s.speed, s.speed_saved), (150, true));
}

#[test]
fn the_speed_stops_at_its_edges() {
    let mut a = app_on(|s| s.speed = 280);
    adjust(&mut a, true);
    adjust(&mut a, true);
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Speed(300))], "clamped, then nothing to send");
    let mut a = app_on(|s| s.speed = 60);
    adjust(&mut a, false);
    adjust(&mut a, false);
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Speed(50))]);
}

#[test]
fn a_fixed_speed_is_not_stepped() {
    let mut a = app_on(|s| s.speed_at = SpeedPlace::Nowhere);
    adjust(&mut a, true);
    assert_eq!(sent(&mut a), vec![]);
}

#[test]
fn enter_on_a_voice_sends_its_name() {
    let mut a = app_on(|_| {});
    choose(&mut a, true);
    assert_eq!(a.voice.cursor, Some(1));
    assert_eq!(sent(&mut a), vec![], "moving the chooser sends nothing");
    activate(&mut a, &VoiceItem::Choice, &env_of(None, None), Instant::now());
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Voice("Beta".into()))]);
    let Some(VoiceBody::On(s)) = a.data.voice.ready() else { panic!("not on") };
    assert_eq!(s.voice, Some(VoicePick { index: 1, from: VoiceFrom::Saved }));
    assert_eq!(a.voice.cursor, None);
}

#[test]
fn the_chooser_stops_at_both_ends() {
    let mut a = app_on(|_| {});
    choose(&mut a, false);
    assert_eq!(shown(&a), Some(0));
    choose(&mut a, true);
    choose(&mut a, true);
    assert_eq!(shown(&a), Some(1));
}

#[test]
fn a_stale_voice_is_overwritten_by_enter_on_the_first() {
    let mut a = app_on(|s| s.voice = Some(VoicePick { index: 0, from: VoiceFrom::Stale }));
    activate(&mut a, &VoiceItem::Choice, &env_of(None, None), Instant::now());
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Voice("Alpha".into()))]);
    // Enter on the voice already saved sends nothing.
    activate(&mut a, &VoiceItem::Choice, &env_of(None, None), Instant::now());
    assert_eq!(sent(&mut a), vec![]);
}

#[test]
fn edit_hands_the_editor_the_lexicon() {
    let mut a = app_on(|_| {});
    activate(&mut a, &VoiceItem::Edit, &env_of(Some("vi"), Some("nano")), Instant::now());
    let want = Foreground { argv: vec!["vi".into(), "/home/u/.config/alpheus/lexicon.txt".into()], intro: None, tab: Tab::Voice };
    assert_eq!(a.take_foreground(), Some(want));
    assert_eq!(sent(&mut a), vec![], "nothing goes through the worker");
}

#[test]
fn edit_without_an_editor_says_so() {
    let mut a = app_on(|_| {});
    let now = Instant::now() + std::time::Duration::from_secs(1000);
    activate(&mut a, &VoiceItem::Edit, &env_of(None, Some("  ")), now);
    assert_eq!(a.take_foreground(), None);
    assert_eq!(a.toasts.last().map(|t| t.until), Some(now + crate::app::TOAST_TTL), "the toast runs on the caller's clock");
    assert_eq!(a.status.error.as_deref(), Some("set $EDITOR to edit"));
    assert!(a.toasts.last().is_some_and(|t| t.error));
}

#[test]
fn reset_and_try_send_their_verb() {
    let mut a = app_on(|_| {});
    activate(&mut a, &VoiceItem::Reset, &env_of(None, None), Instant::now());
    activate(&mut a, &VoiceItem::Try, &env_of(None, None), Instant::now());
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Reset), Request::Do(Op::VoiceSample)]);
}

#[test]
fn each_change_reads_the_tab_again() {
    let now = Instant::now();
    for op in [Op::VoiceSet(VoiceSet::Speed(125)), Op::VoiceSet(VoiceSet::Voice("Beta".into())), Op::VoiceSet(VoiceSet::Reset)] {
        assert_eq!(op.domains(), &[Domain::Voice], "{op:?} makes the page's read stale");
        let mut a = app_on(|_| {});
        a.on_update(Update::Done(op, Ok(())), now);
        assert_eq!(sent(&mut a), vec![Request::Refresh(vec![Domain::Voice])]);
    }
}

#[test]
fn a_read_that_left_before_a_change_does_not_undo_it() {
    let now = Instant::now();
    let mut a = app_on(|s| s.speed = 100);
    adjust(&mut a, true);
    let mut old = settings();
    old.speed = 100;
    a.on_update(Update::Voice(Ok(VoiceBody::On(old))), now);
    let Some(VoiceBody::On(s)) = a.data.voice.ready() else { panic!("not on") };
    assert_eq!(s.speed, 125, "the stale read is dropped while the change is in flight");
}

#[test]
fn a_refusal_names_the_daemon_words() {
    let now = Instant::now();
    let mut a = app_on(|_| {});
    let e = alpheus_common::backends::BackendError::Daemon("dictation is running".into());
    a.on_update(Update::Done(Op::VoiceSample, Err(e)), now);
    assert_eq!(a.status.error.as_deref(), Some("Sample: dictation is running"));
}

#[test]
fn the_worker_asks_the_daemon_through_the_voice_backend() {
    use crate::app::worker::{fetch, perform};
    let f = std::sync::Arc::new(crate::exec::fake::FakeExecutor::new());
    let mut b = crate::backends::Backends::system_isolated(f, std::env::temp_dir().join("alpheus-voice-worker"));
    let fake = std::sync::Arc::new(FakeVoice::new(Ok(VoiceBody::Off)));
    b.voice = fake.clone();
    assert_eq!(fetch(&b, Domain::Voice), Update::Voice(Ok(VoiceBody::Off)));
    for to in [VoiceSet::Speed(150), VoiceSet::Voice("Alpha".into()), VoiceSet::Reset] {
        assert!(perform(&b, &Op::VoiceSet(to)).is_ok());
    }
    assert!(perform(&b, &Op::VoiceSample).is_ok());
    assert_eq!(*fake.set_to.lock().unwrap(), vec![VoiceSet::Speed(150), VoiceSet::Voice("Alpha".into()), VoiceSet::Reset]);
    assert_eq!(*fake.samples.lock().unwrap(), 1);
}

#[test]
fn keys_reach_the_rows() {
    let now = Instant::now();
    let mut a = app_on(|s| s.speed = 100);
    assert_eq!(a.focused(), Some(Item::Voice(VoiceItem::Speed)));
    a.adjust(1, now);
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Speed(125))]);
    a.move_focus(1);
    a.adjust(1, now);
    assert_eq!(a.voice.cursor, Some(1));
    a.activate(now);
    assert_eq!(sent(&mut a), vec![set(VoiceSet::Voice("Beta".into()))]);
    a.move_focus(1);
    a.activate(now);
    assert_eq!(sent(&mut a), vec![Request::Do(Op::VoiceSample)]);
}

#[test]
fn the_page_is_never_read_on_a_period() {
    let later = Instant::now() + std::time::Duration::from_secs(3600);
    for read in [Loadable::Ready(VoiceBody::Off), Loadable::Failed("the alpheus daemon is not running".into()), Loadable::Loading] {
        let mut a = app_on(|_| {});
        a.data.voice = read;
        a.on_tick(later);
        assert_eq!(sent(&mut a), vec![], "a tick read the Voice page");
    }
}
