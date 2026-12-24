//! The host over a fake applier: no Wayland, the world is a `Facts`. Every sequence of up to four
//! operations is run and the invariants of docs/ARCHITECTURE.md are read after each refresh.

use super::apply::{Applier, refresh};
use super::popup_ask::PopupAsk;
use super::types::Asked;
use super::*;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use alpheus_vocab::popup::anchor::Anchor;
use alpheus_vocab::popup::module_popup::ModulePopup;

const QUICK: PopupKind = PopupKind::Module(ModulePopup::Quick);
const CALENDAR: PopupKind = PopupKind::Module(ModulePopup::Calendar);
const POPUP: Shown = Shown::Popup;
const LAUNCHER: Shown = Shown::Overlay(OverlayKind::Launcher);
const NOTES: Shown = Shown::Overlay(OverlayKind::Notes);

/// What the fake applier saw, in order.
#[derive(Debug, Clone, PartialEq)]
enum Ev {
    Prepare,
    PrepareFailed,
    /// The pass was cut and what `Prepare` made let go.
    Unprepared,
    /// `prepared`: the popup ask this close serves was prepared (None: an explicit close, or no popup ask).
    Flush {
        target: Shown,
        prepared: Option<bool>,
    },
    Drop(Shown),
    Closed(Shown),
    Open(Asked),
    OpenFailed,
    Keyboard(bool),
    Paint(Vec<usize>),
}

/// The owners' side: what is shown, what was done, and the faults to inject.
struct Fake {
    host: Host,
    world: Facts,
    log: Vec<Ev>,
    fail_prepare: bool,
    fail_open: bool,
    /// The next close of the popup panics after its flush.
    panic_close: bool,
    /// The next call of this step panics.
    panic_at: Option<&'static str>,
    /// The keyboard as the host asked for it (true: bound).
    requested: bool,
    /// Whether the last wanted state was the launcher alone (its close keeps the keyboard).
    holder: Wanted,
    answers: Vec<Answer>,
    asked: Vec<Asked>,
    bodies: Vec<String>,
    /// What a check found wrong in the applier's own preconditions.
    bad: Vec<String>,
}

impl Fake {
    fn new() -> Fake {
        Fake {
            host: Host::default(),
            world: Facts::default(),
            log: Vec::new(),
            fail_prepare: false,
            fail_open: false,
            panic_close: false,
            panic_at: None,
            requested: false,
            holder: Wanted::No,
            answers: Vec::new(),
            asked: Vec::new(),
            bodies: Vec::new(),
            bad: Vec::new(),
        }
    }

    fn popup_ask(&mut self, kind: PopupKind) {
        let id = self.bodies.len().to_string();
        let input = if kind == PopupKind::Tooltip { Input::Tooltip } else { Input::Grab };
        let anchor = Anchor { output: "DP-1".into(), start: 0, end: 2 };
        self.host.ask_open(OpenAsk::Popup(PopupAsk::new(kind, anchor, (10, 3), input, PopupBody::Tooltip(id.clone()))));
        self.bodies.push(id);
        self.asked.push(Asked::Popup(kind));
    }

    fn overlay_ask(&mut self, kind: OverlayKind) {
        self.host.ask_open(OpenAsk::Overlay(kind));
        self.asked.push(Asked::Overlay(kind));
    }

    fn close_ask(&mut self, target: Shown) {
        let why = match target {
            Shown::Popup => Why::Popup(PopupClose::Escape),
            Shown::Overlay(_) => Why::Overlay(CloseReason::Escape),
        };
        self.host.ask_close(target, why);
    }

    /// The compositor or the owner took `target` away, with no ask.
    fn gone(&mut self, target: Shown) {
        match target {
            Shown::Popup => self.world.set_popup(None),
            Shown::Overlay(kind) => self.world.set_overlay(kind, false),
        }
    }

    /// One refresh, then its answers collected.
    fn refresh(&mut self) {
        refresh(self);
        let mut answers = self.host.take_answers();
        self.answers.append(&mut answers);
    }

    /// Panics once when `step` is the one the test armed.
    fn boom(&mut self, step: &'static str) {
        if self.panic_at == Some(step) {
            self.panic_at = None;
            panic!("an owner's {step}");
        }
    }

    fn painted(&self) -> usize {
        self.log.iter().filter(|e| matches!(e, Ev::Paint(_))).count()
    }
}

impl Applier for Fake {
    fn host(&mut self) -> &mut Host {
        &mut self.host
    }

    fn facts(&self) -> Facts {
        self.world
    }

    fn prepare(&mut self) -> Result<(), Refusal> {
        self.boom("prepare");
        if std::mem::take(&mut self.fail_prepare) {
            self.log.push(Ev::PrepareFailed);
            return Err(Refusal::Unavailable);
        }
        self.log.push(Ev::Prepare);
        Ok(())
    }

    fn close(&mut self, target: Shown, why: Why) {
        if !self.world.shows(target) {
            self.bad.push(format!("closed {target:?}, which is gone"));
        }
        let explicit = matches!(why, Why::Popup(PopupClose::Escape) | Why::Overlay(CloseReason::Escape));
        let prepared = (!explicit && matches!(self.host.current(), Some(OpenAsk::Popup(_)))).then(|| self.host.prepared());
        self.log.push(Ev::Flush { target, prepared });
        if target == POPUP && std::mem::take(&mut self.panic_close) {
            panic!("an owner's flush");
        }
        self.gone(target);
        self.log.push(Ev::Drop(target));
        self.log.push(Ev::Closed(target));
    }

    fn fail(&mut self, target: Shown) {
        self.gone(target);
    }

    fn open(&mut self) -> Result<(), Refusal> {
        self.boom("open");
        if std::mem::take(&mut self.fail_open) && matches!(self.host.current(), Some(OpenAsk::Popup(_))) {
            self.log.push(Ev::OpenFailed);
            return Err(Refusal::Failed);
        }
        match self.host.current().map(OpenAsk::asked) {
            Some(Asked::Popup(kind)) => {
                self.host.touch(); // `Popups::install` tells the host
                self.world.set_popup(Some((kind, kind.grabs())));
                let _ = self.host.take_body();
                self.log.push(Ev::Open(Asked::Popup(kind)));
            }
            Some(Asked::Overlay(kind)) => {
                self.world.set_overlay(kind, true);
                self.log.push(Ev::Open(Asked::Overlay(kind)));
            }
            None => self.bad.push("opened with no ask".into()),
        }
        Ok(())
    }

    fn keyboard(&mut self, wanted: bool) {
        self.boom("keyboard");
        self.requested = wanted;
        self.log.push(Ev::Keyboard(wanted));
    }

    fn paint(&mut self, rows: Boxed) {
        self.boom("paint");
        self.log.push(Ev::Paint(rows.separators));
    }
}

fn rows(tag: usize) -> Boxed {
    Boxed { separators: vec![tag], ..Boxed::default() }
}

/// The answers as `(kind, how)` for a short comparison.
fn answered(f: &Fake) -> Vec<(Asked, Option<Refusal>)> {
    f.answers
        .iter()
        .map(|a| match a {
            Answer::Opened(k) => (*k, None),
            Answer::Refused { asked, why, .. } => (*asked, Some(*why)),
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum Op {
    AskPopup(PopupKind),
    AskOverlay(OverlayKind),
    Close(Shown),
    SurfaceGone(Shown),
    FailNextPrepare,
    FailNextOpen,
    Refresh,
}

const OPS: [Op; 18] = [
    Op::AskPopup(QUICK),
    Op::AskPopup(CALENDAR),
    Op::AskPopup(PopupKind::Menu),
    Op::AskPopup(PopupKind::Tooltip),
    Op::AskOverlay(OverlayKind::Launcher),
    Op::AskOverlay(OverlayKind::Notes),
    Op::AskOverlay(OverlayKind::Select),
    Op::AskOverlay(OverlayKind::Pick),
    Op::Close(POPUP),
    Op::Close(LAUNCHER),
    Op::Close(NOTES),
    Op::Close(Shown::Overlay(OverlayKind::Select)),
    Op::Close(Shown::Overlay(OverlayKind::Pick)),
    Op::SurfaceGone(POPUP),
    Op::SurfaceGone(LAUNCHER),
    Op::FailNextPrepare,
    Op::FailNextOpen,
    Op::Refresh,
];

fn apply(f: &mut Fake, op: Op) {
    match op {
        Op::AskPopup(kind) => f.popup_ask(kind),
        Op::AskOverlay(kind) => f.overlay_ask(kind),
        Op::Close(target) => f.close_ask(target),
        Op::SurfaceGone(target) => f.gone(target),
        Op::FailNextPrepare => f.fail_prepare = true,
        Op::FailNextOpen => f.fail_open = true,
        Op::Refresh => {
            f.refresh();
            check(f);
        }
    }
}

/// Every sequence of one to four operations, each ending with a refresh.
fn every_sequence(mut each: impl FnMut(&[Op])) {
    let mut ops = [Op::Refresh; 4];
    for len in 1..=4 {
        let mut at = [0usize; 4];
        loop {
            for (i, op) in ops.iter_mut().enumerate().take(len) {
                *op = OPS[at[i]];
            }
            each(&ops[..len]);
            let Some(i) = (0..len).rev().find(|&i| at[i] + 1 < OPS.len()) else { break };
            at[i] += 1;
            at[i + 1..len].iter_mut().for_each(|a| *a = 0);
        }
    }
}

fn run(seq: &[Op]) -> Fake {
    let mut f = Fake::new();
    for &op in seq {
        apply(&mut f, op);
    }
    f.refresh();
    check(&mut f);
    f
}

/// The invariants, after a refresh.
fn check(f: &mut Fake) {
    let w = f.world;
    // I2: at most one overlay; nothing shares the screen with one.
    assert!(w.overlays().count() <= 1, "two overlays: {w:?}");
    assert!(w.popup().is_none() || w.overlays().next().is_none(), "a popup with an overlay: {w:?}");
    // I3: the keyboard request follows the facts, but for the launcher's kept keyboard.
    match Wanted::of(&w) {
        Wanted::No => assert!(!f.requested || f.holder == Wanted::LauncherOnly, "released keyboard still requested: {w:?}"),
        now => {
            assert!(f.requested, "the keyboard is wanted and not requested: {w:?}");
            f.holder = now;
        }
    }
    // I11: settled.
    assert!(f.host.next_step(&w).is_none(), "the host did not settle");
    assert!(f.host.current().is_none(), "an ask is left waiting");
    // I5: every ask answered exactly once, a refused popup with its own body.
    let (mut asked, mut got): (Vec<_>, Vec<_>) = (f.asked.iter().map(|a| format!("{a:?}")).collect(), vec![]);
    got.extend(f.answers.iter().map(|a| match a {
        Answer::Opened(k) | Answer::Refused { asked: k, .. } => format!("{k:?}"),
    }));
    asked.sort();
    got.sort();
    assert_eq!(asked, got, "an ask unanswered or answered twice");
    let mut ids: Vec<&str> = f
        .answers
        .iter()
        .filter_map(|a| match a {
            Answer::Refused { body: Some(PopupBody::Tooltip(id)), .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let refused_popups = f.answers.iter().filter(|a| matches!(a, Answer::Refused { asked: Asked::Popup(_), .. })).count();
    assert_eq!(ids.len(), refused_popups, "a refused popup lost its body, or two share one");
    // I4 and the order of an open: a close is flush, drop, closed; a popup's open is prepared before
    // it closes anything; a failed prepare closes nothing.
    for (i, e) in f.log.iter().enumerate() {
        match e {
            Ev::Flush { target, prepared } => {
                assert_eq!(f.log.get(i + 1), Some(&Ev::Drop(*target)), "a close is flush, drop, closed: {:?}", f.log);
                assert!(prepared.unwrap_or(true), "a close before Prepare: {:?}", f.log);
                assert_ne!(i.checked_sub(1).and_then(|p| f.log.get(p)), Some(&Ev::PrepareFailed), "a failed prepare closed: {:?}", f.log);
            }
            Ev::Drop(t) => assert_eq!(f.log.get(i + 1), Some(&Ev::Closed(*t)), "closed does not follow the drop: {:?}", f.log),
            _ => {}
        }
    }
    assert!(f.bad.is_empty(), "{:?}", f.bad);
}

#[test]
fn every_sequence_keeps_the_invariants() {
    let mut count = 0usize;
    every_sequence(|seq| {
        run(seq);
        count += 1;
    });
    assert!(count > 100_000, "the driver covers the sequences: {count}");
}

#[test]
fn quick_over_quick_prepares_closes_the_old_then_opens() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.refresh();
    f.popup_ask(QUICK);
    f.refresh();
    use Ev::*;
    let quick = Asked::Popup(QUICK);
    assert_eq!(
        f.log,
        [
            Prepare,
            Open(quick),
            Keyboard(true),
            Prepare,
            Flush { target: POPUP, prepared: Some(true) },
            Drop(POPUP),
            Closed(POPUP),
            Open(quick)
        ]
    );
    assert_eq!(answered(&f), [(quick, None), (quick, None)]);
}

#[test]
fn two_asks_in_one_pass_refuse_the_first_superseded_with_its_body() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.popup_ask(CALENDAR);
    f.refresh();
    assert_eq!(answered(&f), [(Asked::Popup(QUICK), Some(Refusal::Superseded(Asked::Popup(CALENDAR)))), (Asked::Popup(CALENDAR), None)]);
    assert!(matches!(&f.answers[0], Answer::Refused { body: Some(PopupBody::Tooltip(id)), .. } if id == "0"), "the first body comes back");
    assert_eq!(f.world.popup(), Some((CALENDAR, true)));
    assert_eq!(f.log.iter().filter(|e| **e == Ev::Prepare).count(), 1, "only the second is prepared");
}

#[test]
fn a_refused_prepare_closes_nothing() {
    let mut f = Fake::new();
    f.overlay_ask(OverlayKind::Launcher);
    f.refresh();
    f.popup_ask(QUICK);
    f.fail_prepare = true;
    f.refresh();
    assert!(f.world.overlay(OverlayKind::Launcher), "the launcher is still shown");
    assert_eq!(&f.log[f.log.len() - 1..], [Ev::PrepareFailed]);
    assert_eq!(answered(&f)[1], (Asked::Popup(QUICK), Some(Refusal::Unavailable)));
    assert!(matches!(&f.answers[1], Answer::Refused { body: Some(_), .. }), "the body comes back");
}

#[test]
fn a_failed_open_after_the_close_answers_refused() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.refresh();
    f.popup_ask(CALENDAR);
    f.fail_open = true;
    f.refresh();
    assert_eq!(f.world.popup(), None, "the old popup is gone: the one residual");
    assert_eq!(answered(&f)[1], (Asked::Popup(CALENDAR), Some(Refusal::Failed)));
    assert!(matches!(&f.answers[1], Answer::Refused { body: Some(_), .. }), "the body comes back");
    assert!(!f.requested, "nothing grabs, the keyboard goes");
}

#[test]
fn repaint_twice_paints_once() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.refresh();
    f.host.repaint(QUICK, rows(1));
    f.host.repaint(QUICK, rows(2));
    f.refresh();
    assert_eq!(f.painted(), 1);
    assert_eq!(f.log.last(), Some(&Ev::Paint(vec![2])), "the last rows of the pass");
    f.gone(POPUP);
    f.host.repaint(QUICK, rows(3));
    f.refresh();
    assert_eq!(f.painted(), 1, "a gone popup is not painted");
}

#[test]
fn a_panicking_owner_closes_itself_only() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.refresh();
    f.panic_close = true;
    f.overlay_ask(OverlayKind::Launcher);
    f.refresh();
    assert_eq!(f.world.popup(), None, "the popup's fail path dropped it");
    assert!(f.world.overlay(OverlayKind::Launcher), "the ask went on and opened");
    assert_eq!(answered(&f)[1], (Asked::Overlay(OverlayKind::Launcher), None));
}

/// Every owner call of a pass is guarded: a panic costs that call, never the pass or the daemon.
#[test]
fn a_panic_in_prepare_refuses_the_ask_and_closes_nothing() {
    let mut f = Fake::new();
    f.overlay_ask(OverlayKind::Launcher);
    f.refresh();
    f.popup_ask(QUICK);
    f.panic_at = Some("prepare");
    f.refresh();
    assert!(f.world.overlay(OverlayKind::Launcher), "nothing was closed");
    assert_eq!(answered(&f)[1], (Asked::Popup(QUICK), Some(Refusal::Unavailable)));
    assert!(matches!(&f.answers[1], Answer::Refused { body: Some(_), .. }), "the body comes back");
}

#[test]
fn a_panic_in_open_refuses_the_ask_and_drops_the_popup() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.panic_at = Some("open");
    f.refresh();
    assert_eq!(f.world.popup(), None);
    assert_eq!(answered(&f), [(Asked::Popup(QUICK), Some(Refusal::Failed))]);
    f.popup_ask(CALENDAR);
    f.refresh();
    assert!(f.world.popup().is_some(), "the next ask opens");
}

#[test]
fn a_panic_in_the_paint_costs_that_paint_only() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.refresh();
    f.panic_at = Some("paint");
    f.host.repaint(QUICK, rows(1));
    f.refresh();
    f.host.repaint(QUICK, rows(2));
    f.refresh();
    assert_eq!(f.painted(), 1, "the next paint runs: {:?}", f.log);
}

#[test]
fn a_panic_in_the_keyboard_costs_that_request_only() {
    let mut f = Fake::new();
    f.panic_at = Some("keyboard");
    f.popup_ask(QUICK);
    f.refresh();
    assert!(f.world.popup().is_some(), "the popup opened");
    f.popup_ask(CALENDAR);
    f.refresh();
    assert!(f.world.popup().is_some(), "and the next ask opens");
}

#[test]
fn a_tooltip_never_replaces_an_ask_of_another_kind() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.popup_ask(PopupKind::Tooltip);
    f.refresh();
    assert_eq!(f.world.popup().map(|(k, _)| k), Some(QUICK), "the panel opened, the tooltip did not take its place");
    assert_eq!(answered(&f), [(Asked::Popup(PopupKind::Tooltip), Some(Refusal::Outranked)), (Asked::Popup(QUICK), None)]);
    assert!(matches!(&f.answers[0], Answer::Refused { body: Some(_), .. }), "the tooltip's body comes back");
    // The other way round, the tooltip waiting gives way.
    let mut f = Fake::new();
    f.popup_ask(PopupKind::Tooltip);
    f.popup_ask(CALENDAR);
    f.refresh();
    assert_eq!(answered(&f)[0], (Asked::Popup(PopupKind::Tooltip), Some(Refusal::Superseded(Asked::Popup(CALENDAR)))));
}

/// The answers of a pass may leave new asks (the panel's resume repaints or closes): they are
/// applied in the same pass, a few rounds at most.
#[test]
fn the_asks_an_answer_leaves_are_applied_in_the_same_pass() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    let mut routed = 0;
    let rest = settle(&mut f, |f| {
        routed += 1;
        let answers = f.host.take_answers();
        if matches!(answers.first(), Some(Answer::Opened(_))) {
            f.host.repaint(QUICK, rows(7)); // what `quick_opened`'s resume does
        }
        answers
    });
    assert_eq!(rest.len(), 1, "the answers come back once");
    assert_eq!(routed, 2, "a second round for the repaint");
    assert_eq!(f.painted(), 1, "painted in this pass: {:?}", f.log);
    // A router that asks again forever is cut.
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    let mut rounds = 0;
    settle(&mut f, |f| {
        rounds += 1;
        f.host.repaint(QUICK, rows(rounds));
        f.host.take_answers()
    });
    assert_eq!(rounds, MAX_ROUNDS, "bounded");
}

/// A repaint or a close is for the kind of popup its owner meant: another kind shown by then is
/// left alone (no quick rows painted into a menu, no menu closed for the panel).
#[test]
fn a_repaint_or_a_close_of_another_kind_is_dropped() {
    let mut f = Fake::new();
    f.popup_ask(PopupKind::Menu);
    f.refresh();
    f.host.repaint(QUICK, rows(1));
    f.host.close_popup(QUICK, PopupClose::Escape);
    f.refresh();
    assert_eq!(f.painted(), 0, "no quick rows in a menu: {:?}", f.log);
    assert!(f.world.popup().is_some(), "the menu stays");
    f.host.close_popup(PopupKind::Menu, PopupClose::Escape);
    f.host.repaint(PopupKind::Menu, rows(2));
    f.refresh();
    assert_eq!(f.painted(), 0, "closed first, so nothing to paint");
    assert!(f.world.popup().is_none(), "its own kind closes it");
}

#[test]
fn a_tooltip_never_closes_an_overlay() {
    for overlay in [OverlayKind::Launcher, OverlayKind::Notes] {
        let mut f = Fake::new();
        f.overlay_ask(overlay);
        f.refresh();
        let before = f.log.len();
        f.popup_ask(PopupKind::Tooltip);
        f.refresh();
        assert!(f.world.overlay(overlay) && f.world.popup().is_none());
        assert_eq!(f.log.len(), before, "nothing ran, not even a prepare: {:?}", f.log);
        assert_eq!(answered(&f)[1], (Asked::Popup(PopupKind::Tooltip), Some(Refusal::Overlay)));
    }
}

#[test]
fn a_grabbing_popup_closes_the_launcher_and_the_notepad() {
    for overlay in [OverlayKind::Launcher, OverlayKind::Notes] {
        let mut f = Fake::new();
        f.overlay_ask(overlay);
        f.refresh();
        f.popup_ask(PopupKind::Menu);
        f.refresh();
        assert!(!f.world.overlay(overlay));
        assert_eq!(f.world.popup(), Some((PopupKind::Menu, true)));
    }
}

#[test]
fn a_tooltip_replaces_a_popup() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    f.refresh();
    f.popup_ask(PopupKind::Tooltip);
    f.refresh();
    assert_eq!(f.world.popup(), Some((PopupKind::Tooltip, false)));
    assert!(!f.requested, "a tooltip wants no keyboard");
}

#[test]
fn closing_what_is_gone_is_a_no_op() {
    let mut f = Fake::new();
    f.close_ask(POPUP);
    f.close_ask(LAUNCHER);
    f.refresh();
    assert!(f.log.is_empty() && f.answers.is_empty());
    f.popup_ask(QUICK);
    f.refresh();
    f.gone(POPUP);
    f.refresh();
    f.close_ask(POPUP);
    let before = f.log.len();
    f.refresh();
    assert_eq!(f.log.len(), before, "{:?}", f.log);
}

#[test]
fn the_launchers_close_keeps_the_keyboard_and_a_popups_releases_it() {
    let mut f = Fake::new();
    f.overlay_ask(OverlayKind::Launcher);
    f.refresh();
    assert!(f.requested);
    f.gone(LAUNCHER);
    f.refresh();
    assert!(f.requested, "the launcher's close leaves the keyboard bound");
    assert_eq!(f.log.iter().filter(|e| **e == Ev::Keyboard(false)).count(), 0);
    f.popup_ask(QUICK);
    f.refresh();
    f.gone(POPUP);
    f.refresh();
    assert!(!f.requested, "a popup's close releases it");
}

#[test]
fn an_ask_that_cannot_settle_is_refused_at_the_bound() {
    // An applier whose close changes nothing: the step bound cuts the pass instead of looping.
    struct Stuck(Fake);
    impl Applier for Stuck {
        fn host(&mut self) -> &mut Host {
            &mut self.0.host
        }
        fn facts(&self) -> Facts {
            self.0.facts()
        }
        fn prepare(&mut self) -> Result<(), Refusal> {
            Ok(())
        }
        fn close(&mut self, target: Shown, _: Why) {
            self.0.log.push(Ev::Closed(target));
        }
        fn unprepare(&mut self) {
            self.0.log.push(Ev::Unprepared);
        }
        fn fail(&mut self, _: Shown) {}
        fn open(&mut self) -> Result<(), Refusal> {
            Ok(())
        }
        fn keyboard(&mut self, _: bool) {}
        fn paint(&mut self, _: Boxed) {}
    }
    let mut s = Stuck(Fake::new());
    s.0.world.set_overlay(OverlayKind::Launcher, true);
    s.0.popup_ask(QUICK);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| refresh(&mut s)));
    // Debug builds assert; release builds refuse the ask.
    if outcome.is_ok() {
        assert_eq!(answered_of(&mut s.0), [(Asked::Popup(QUICK), Some(Refusal::Bound))]);
    }
    assert!(s.0.log.contains(&Ev::Unprepared), "what Prepare made is let go when the pass is cut: {:?}", s.0.log);
    // The close the bound cut off still runs: a grab is never left behind.
    let cut = s.0.log.iter().position(|e| *e == Ev::Unprepared).unwrap();
    assert!(s.0.log[cut..].iter().any(|e| matches!(e, Ev::Closed(_))), "the pending close runs after the abandon: {:?}", s.0.log);
}

fn answered_of(f: &mut Fake) -> Vec<(Asked, Option<Refusal>)> {
    f.answers.append(&mut f.host.take_answers());
    answered(f)
}

/// A pass that asked nothing and changed no surface runs no step and routes nothing: the host's
/// code is not even entered (the memory cost of touching its pages every pass). Only a keyboard
/// that disagrees with the facts wakes it (`a_change_without_touch_...`).
#[test]
fn a_pass_with_nothing_asked_runs_no_step_and_routes_nothing() {
    let mut f = Fake::new();
    let mut routed = 0;
    let rest = settle(&mut f, |f| {
        routed += 1;
        f.host.take_answers()
    });
    assert!(rest.is_empty());
    assert_eq!(routed, 0, "nothing to route");
    assert!(f.log.is_empty(), "no step ran: {:?}", f.log);
}

/// What the owners change under the host (an overlay opening by itself, a popup closed by the
/// compositor) is told by `touch`: the keyboard's request follows in the next settle, then the host
/// rests again.
#[test]
fn a_touched_host_follows_the_facts_once_then_rests() {
    let mut f = Fake::new();
    f.world.set_overlay(OverlayKind::Launcher, true);
    f.host.touch();
    settle(&mut f, |f| f.host.take_answers());
    assert_eq!(f.log, [Ev::Keyboard(true)], "the keyboard follows the launcher");
    f.world.set_overlay(OverlayKind::Launcher, false);
    f.log.clear();
    settle(&mut f, |f| f.host.take_answers());
    assert!(f.log.is_empty(), "untouched, it rests: {:?}", f.log);
}

/// A change of what is shown that nobody told the host of (no `touch`) still gets its keyboard
/// request: the host compares what it asked for with what the facts want.
#[test]
fn a_change_without_touch_still_gets_the_keyboard_request() {
    let mut f = Fake::new();
    f.world.set_overlay(OverlayKind::Launcher, true);
    settle(&mut f, |f| f.host.take_answers());
    assert_eq!(f.log, [Ev::Keyboard(true)]);
}

/// An ask, a close and a repaint each wake the host; the refresh's own work does not keep it awake.
#[test]
fn an_ask_wakes_the_host_and_its_own_work_does_not() {
    let mut f = Fake::new();
    f.popup_ask(QUICK);
    let mut rounds = 0;
    settle(&mut f, |f| {
        rounds += 1;
        f.host.take_answers()
    });
    assert_eq!(rounds, 1, "one round: what the refresh did is settled in it");
    assert!(!f.host.take_dirty(), "and the host rests");
    f.host.close_popup(QUICK, PopupClose::Escape);
    assert!(f.host.take_dirty(), "a close wakes it");
    f.host.repaint(QUICK, rows(1));
    assert!(f.host.take_dirty(), "a repaint wakes it");
}

/// A verb pressed twice at once finds the first open still waiting: the host says so, so the second
/// is ignored as the debounce it is; once applied (or refused) the ask is no longer waiting.
#[test]
fn an_ask_waiting_in_the_pass_is_asking_until_it_is_applied() {
    let mut f = Fake::new();
    assert!(!f.host.is_asking(QUICK));
    f.popup_ask(QUICK);
    assert!(f.host.is_asking(QUICK) && !f.host.is_asking(CALENDAR), "its own kind only");
    f.refresh();
    assert!(!f.host.is_asking(QUICK), "applied: it is shown, not waiting");
}
