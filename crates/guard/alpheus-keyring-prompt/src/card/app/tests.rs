//! Tests of the program without a compositor or a bus: the read-and-write loop over a fake wire,
//! the effects a step turns into, the state kept before the first card, the
//! test-only limit, and the driver's view, keys and answers.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use alpheus_card::input::field::notice::Notice;

use super::*;
use crate::card::before::IDLE;
use crate::card::labels::DEFAULT_TITLE;
use crate::prompt::caller::Caller;
use crate::prompt::out::Out;
use crate::prompt::props::Props;
use crate::prompt::variant::Variant;
use crate::wire::exchange::Exchange;

/// Batches of calls, handed out one per `read`; every `write` is recorded as words.
#[derive(Default)]
struct FakeWire {
    batches: VecDeque<Vec<In>>,
    /// What each `write` carried, and how many batches were still unread at that moment.
    writes: Vec<(Vec<String>, usize)>,
    reads: usize,
}

impl Wire for FakeWire {
    fn read(&mut self) -> Vec<In> {
        self.reads += 1;
        self.batches.pop_front().unwrap_or_default()
    }

    fn write(&mut self, out: &[Out]) {
        let words = out
            .iter()
            .map(|o| match o {
                Out::Ready { reply, props, .. } => {
                    // The strength gcr reads: 0 for an empty password, 1 otherwise.
                    let strength = props.iter().find_map(|(k, v)| match v {
                        Variant::Int(i) if k == "password-strength" => Some(format!(" strength {i}")),
                        _ => None,
                    });
                    format!("ready {reply}{}", strength.unwrap_or_default())
                }
                Out::Done(_) => "done".to_owned(),
                Out::Error { name, .. } => format!("error {name}"),
                Out::ShowCard => "show".to_owned(),
                Out::UpdateCard => "update".to_owned(),
                Out::HideCard => "hide".to_owned(),
                Out::ArmDeadline => "arm".to_owned(),
                Out::DisarmDeadline => "disarm".to_owned(),
                Out::Idle => "idle".to_owned(),
            })
            .collect();
        self.writes.push((words, self.batches.len()));
    }
}

fn caller(n: u32) -> Caller {
    Caller { name: format!(":1.{n}"), path: format!("/org/gnome/keyring/Prompt/p{n}") }
}

fn perform(n: u32, kind: Kind, changed: &[(&str, Variant)]) -> In {
    In::Perform {
        caller: caller(n),
        kind,
        changed: changed.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect(),
        exchange: Exchange::new().begin(),
    }
}

fn text(s: &str) -> Variant {
    Variant::Str(s.to_owned())
}

fn keyring(batches: Vec<Vec<In>>) -> Keyring<FakeWire> {
    Keyring::new(FakeWire { batches: batches.into(), ..FakeWire::default() }, Duration::from_secs(300))
}

fn words(k: &Keyring<FakeWire>) -> Vec<String> {
    k.wire.writes.iter().flat_map(|(w, _)| w.clone()).collect()
}

#[test]
fn drain_reads_again_until_the_wire_is_empty() {
    // Three batches: a flush may pull in calls the fd never announces, so one wake reads them all.
    let mut k = keyring(vec![vec![In::Begin(caller(1))], vec![perform(1, Kind::Password, &[])], vec![In::Stop(caller(1))]]);
    let mut effects = Vec::new();
    k.drain(&mut effects);
    assert!(k.wire.batches.is_empty(), "every batch read");
    assert_eq!(k.wire.reads, 4, "until a read returns nothing");
    assert_eq!(k.wire.writes.len(), 3, "one write per call");
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Show)).count(), 1);
    assert!(matches!(effects.last(), Some(Effect::Idle)));
}

#[test]
fn each_call_is_written_before_the_next_read() {
    let mut k = keyring(vec![vec![In::Begin(caller(1)), In::Begin(caller(2))], vec![In::Stop(caller(1))]]);
    k.drain(&mut Vec::new());
    let unread: Vec<usize> = k.wire.writes.iter().map(|(_, left)| *left).collect();
    assert_eq!(unread, [1, 1, 0], "both calls of the first batch written before the second is read");
}

#[test]
fn begin_cancels_the_idle_exit() {
    let mut k = keyring(vec![vec![In::Begin(caller(1))]]);
    let mut effects = Vec::new();
    k.drain(&mut effects);
    assert!(matches!(effects.as_slice(), [Effect::Busy]), "{effects:?}");
}

#[test]
fn the_deadline_counts_from_the_call_s_arrival() {
    let mut k = keyring(vec![vec![In::Begin(caller(1)), perform(1, Kind::Confirm, &[])]]);
    let before = Instant::now();
    let mut effects = Vec::new();
    k.drain(&mut effects);
    let at = effects.iter().find_map(|e| if let Effect::Arm(at) = e { Some(*at) } else { None }).expect("armed");
    assert!(at >= before + Duration::from_secs(300) && at <= Instant::now() + Duration::from_secs(300));
}

#[test]
fn an_answer_is_written_then_the_wire_read_again() {
    let mut k = keyring(vec![vec![In::Begin(caller(1)), perform(1, Kind::Password, &[])]]);
    k.drain(&mut Vec::new());
    k.wire.batches.push_back(vec![In::Stop(caller(1))]);
    let mut effects = Vec::new();
    k.answer(In::Answered(Answer::Password), Some(b"secret"), &mut effects);
    assert_eq!(words(&k)[3..], ["ready yes strength 1", "disarm", "hide", "done", "idle"]);
    assert!(matches!(effects.as_slice(), [Effect::Disarm, Effect::Hide, Effect::Idle]), "{effects:?}");
}

#[test]
fn before_the_card_the_state_is_kept_for_it() {
    let now = Instant::now();
    let mut b = Before::new(now);
    assert_eq!(b.idle_at, Some(now + IDLE), "a prompter nobody calls exits");
    b.apply(Effect::Busy, now);
    assert_eq!(b.idle_at, None);
    b.apply(Effect::Show, now);
    b.apply(Effect::Arm(now + Duration::from_secs(9)), now);
    assert!(b.card);
    assert_eq!(b.deadline_at, Some(now + Duration::from_secs(9)));
    b.apply(Effect::Disarm, now);
    b.apply(Effect::Hide, now);
    b.apply(Effect::Idle, now);
    assert!(!b.card);
    assert_eq!(b.deadline_at, None);
    assert_eq!(b.idle_at, Some(now + IDLE));
}

#[test]
fn the_limit_is_five_minutes_unless_a_test_build_says_otherwise() {
    assert_eq!(limit_of(None), LIMIT);
    assert_eq!(LIMIT, Duration::from_secs(300));
    assert_eq!(limit_of(Some("garbage")), LIMIT);
    #[cfg(debug_assertions)]
    assert_eq!(limit_of(Some("1500")), Duration::from_millis(1500));
    // The override only shortens: a huge value cannot overflow `Instant::now() + limit`.
    assert_eq!(limit_of(Some(&u64::MAX.to_string())), LIMIT);
    assert!(Instant::now().checked_add(limit_of(Some(&u64::MAX.to_string()))).is_some());
    #[cfg(not(debug_assertions))]
    assert_eq!(limit_of(Some("1500")), LIMIT, "a release build ignores the override");
}

#[test]
fn labels_drop_mnemonics_and_fall_back() {
    let mut props = Props::default();
    assert_eq!(keys_of(&props), "⏎ Continue  Esc Cancel");
    props.continue_label = Some("_Unlock".into());
    props.cancel_label = Some("C_ancel".into());
    assert_eq!(keys_of(&props), "⏎ Unlock  Esc Cancel");
    assert_eq!(title_of(&props), DEFAULT_TITLE);
    props.message = Some("Unlock Keyring".into());
    props.title = Some("A window title".into());
    assert_eq!(title_of(&props), "Unlock Keyring", "the message is the card's title");
}

/// An app with a keyring whose prompt 1 asks `kind`, its card set up as `settle` would.
fn asking(kind: Kind, changed: &[(&str, Variant)]) -> (App<FakeWire>, Field) {
    let mut app = App::new();
    let mut k = keyring(vec![vec![In::Begin(caller(1)), perform(1, kind, changed)]]);
    k.drain(&mut Vec::new());
    app.keyring = Some(k);
    let mut field = Field::new();
    app.prepare(&mut field);
    app.wanted = true;
    (app, field)
}

fn reply_words(app: &App<FakeWire>) -> Vec<String> {
    words(app.keyring.as_ref().unwrap())[3..].to_vec()
}

#[test]
fn the_card_shows_the_caller_s_texts() {
    let (app, field) = asking(
        Kind::Password,
        &[("message", text("Unlock Keyring")), ("description", text("Keyring Default")), ("warning", text("Wrong"))],
    );
    let view = app.view(&field);
    assert_eq!(view.title, "Unlock Keyring");
    assert_eq!(view.message, "Keyring Default");
    assert!(matches!(view.notice, Some(Notice::Error(w)) if w == "Wrong"));
    assert!(matches!(view.body, Body::Field(f) if f.prompt == PASSWORD_PROMPT));
    assert!(view.users.is_empty());
}

#[test]
fn a_confirmation_has_no_field() {
    let (app, field) = asking(Kind::Confirm, &[]);
    assert!(matches!(app.view(&field).body, Body::Confirm));
    assert_eq!(app.view(&field).title, DEFAULT_TITLE);
}

#[test]
fn a_new_password_is_asked_twice() {
    let (mut app, mut field) = asking(Kind::Password, &[("password-new", Variant::Bool(true))]);
    assert_eq!(field.stage(), alpheus_card::input::field::stage::Stage::NewFirst);
    let next = app.action(Action::Mismatch, &mut field);
    assert_eq!(next, Next::Redraw);
    assert!(matches!(field.notice_ref(), Some(Notice::Error(m)) if m == MISMATCH));
}

#[test]
fn submit_sends_the_typed_password_and_wipes_it() {
    let (mut app, mut field) = asking(Kind::Password, &[]);
    for c in "pässwd".chars() {
        field.key(Key::Text(c), 0);
    }
    app.action(Action::Submit, &mut field);
    assert_eq!(reply_words(&app), ["ready yes strength 1", "disarm"], "a typed password, not an empty one");
    assert!(field.secret().is_empty(), "the field is wiped once sent");
    assert!(matches!(app.effects.as_slice(), [Effect::Disarm]), "settled after this dispatch");
}

#[test]
fn cancel_answers_no_and_hides() {
    let (mut app, mut field) = asking(Kind::Confirm, &[]);
    assert_eq!(app.action(Action::Cancel, &mut field), Next::Hide);
    assert_eq!(reply_words(&app), ["ready no", "disarm"]);
    assert!(!app.wanted, "the card lets go of its turn");
}

#[test]
fn an_answered_card_hides_on_escape_only() {
    let (mut app, mut field) = asking(Kind::Password, &[]);
    assert!(app.key(&Key::Escape, &mut field).is_none(), "while asked, the field reads the keys");
    app.action(Action::Submit, &mut field);
    app.wanted = true;
    assert_eq!(app.key(&Key::Text('a'), &mut field), Some(Next::Stay));
    assert!(app.wanted);
    assert_eq!(app.key(&Key::Escape, &mut field), Some(Next::Hide));
    assert!(!app.wanted);
}

#[test]
fn the_field_is_prepared_hidden() {
    let (_, field) = asking(Kind::Password, &[]);
    assert!(matches!(field.view().shown, alpheus_card::input::field::shown::Shown::Dots(0)));
}
