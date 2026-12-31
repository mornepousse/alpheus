//! The OSD leaf's tests: what each message, verb and timer answers, and where a row goes. No
//! Wayland and no clock: each test passes the time it wants.

use super::*;
use alpheus_ipc::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_status::osd::watch::GRACE;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Duration;

fn config(kinds: &[OsdKind]) -> BarConfig {
    let mut c = BarConfig::default();
    if !c.modules.contains(&ModuleId::Osd) {
        c.modules.push(ModuleId::Osd);
    }
    c.osd.kinds = kinds.to_vec();
    c
}

fn bell(dnd: bool) -> Msg {
    Msg::Notifications(NotifyView { unread: 0, dnd, serving: true })
}

/// The leaf told `events` one after the other (each `(message, seconds after the start)`), its
/// answers compared with `expected`, the descriptions of the rows asked (`None`: nothing).
fn check(config: &BarConfig, events: &[(Msg, u64)], expected: &[Option<&str>]) {
    let (mut osd, start) = (OsdApp::new(), Instant::now());
    let got: Vec<Option<String>> = events
        .iter()
        .map(|(m, secs)| match osd.heard(m, config, start + Duration::from_secs(*secs)) {
            Out::Row { what, .. } => Some(what),
            Out::Nothing => None,
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    let expected: Vec<Option<String>> = expected.iter().map(|w| w.map(str::to_string)).collect();
    assert_eq!(got, expected);
}

#[test]
fn a_listed_kind_shows_after_its_baseline_and_grace() {
    let c = config(&[OsdKind::Dnd]);
    let late = GRACE.as_secs() + 1;
    check(&c, &[(bell(false), 0), (bell(true), late)], &[None, Some("dnd on")]);
}

#[test]
fn a_kind_not_listed_or_a_module_off_shows_nothing_and_keeps_no_memory() {
    let late = GRACE.as_secs() + 1;
    check(&config(&[OsdKind::Bluetooth]), &[(bell(false), 0), (bell(true), late)], &[None, None]);
    let mut off = config(&[OsdKind::Dnd]);
    off.modules.retain(|m| *m != ModuleId::Osd);
    check(&off, &[(bell(false), 0), (bell(true), late)], &[None, None]);
    // Not listed means no baseline either: listing it later starts from scratch.
    let mut osd = OsdApp::new();
    let now = Instant::now();
    assert_eq!(osd.heard(&bell(false), &off, now), Out::Nothing);
    assert_eq!(osd.heard(&bell(true), &config(&[OsdKind::Dnd]), now + Duration::from_secs(late)), Out::Nothing);
}

#[test]
fn the_pill_expires_at_its_deadline_and_only_then() {
    let c = config(&[OsdKind::Dnd]);
    let (mut osd, start) = (OsdApp::new(), Instant::now());
    assert!(matches!(osd.show(Pill::Dnd(true), start, &c), Out::Row { .. }));
    let deadline = osd.model.deadline().expect("a shown pill has a deadline");
    assert_eq!(osd.expire(deadline.checked_sub(Duration::from_millis(1)).unwrap()), Out::Nothing, "not before its deadline");
    assert!(osd.model.shown().is_some());
    assert_eq!(osd.expire(deadline), Out::Drop("timeout"));
    assert!(osd.model.shown().is_none() && osd.model.deadline().is_none(), "nothing left to arm");
}

#[test]
fn a_hidden_pill_is_never_reopened() {
    let c = config(&[OsdKind::Dnd]);
    let (mut osd, now) = (OsdApp::new(), Instant::now());
    let _ = osd.show(Pill::Dnd(true), now, &c);
    osd.hidden();
    assert!(osd.model.shown().is_none());
}

#[test]
fn the_brightness_verb_answers_nothing_unless_module_and_kind_are_on() {
    let now = Instant::now();
    let brightness = Request::Osd(OsdVerb::Brightness);
    let mut off = config(&[OsdKind::Brightness]);
    off.modules.retain(|m| *m != ModuleId::Osd);
    assert_eq!(OsdApp::new().verb(&brightness, &off, now), Out::Nothing, "module off");
    assert_eq!(OsdApp::new().verb(&brightness, &config(&[OsdKind::Volume]), now), Out::Nothing, "kind not listed");
    let mut missing = config(&[OsdKind::Brightness]);
    missing.osd.backlight_dir = std::env::temp_dir().join(format!("alpheus-{}-osd-no-backlight", std::process::id()));
    assert_eq!(OsdApp::new().verb(&brightness, &missing, now), Out::Nothing, "no backlight device");
}

#[test]
fn the_osd_show_verb_displays_custom_level_and_text_pills() {
    use alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow;
    let now = Instant::now();
    let lvl = Request::OsdShow(OsdShow::Level { icon: Some('B'), percent: 70 });
    let txt = Request::OsdShow(OsdShow::Text { icon: Some('W'), label: "WireGuard".into(), word: "on".into() });

    let mut off = config(&[]);
    off.modules.retain(|m| *m != ModuleId::Osd);
    assert_eq!(OsdApp::new().verb(&lvl, &off, now), Out::Nothing, "module off");

    let on = config(&[]);
    let mut osd = OsdApp::new();
    assert!(matches!(osd.verb(&lvl, &on, now), Out::Row { what, .. } if what == "custom level"));
    assert!(matches!(osd.verb(&txt, &on, now), Out::Row { what, .. } if what == "custom text"));
}

#[test]
fn a_row_goes_where_the_surface_and_the_focus_say() {
    let one = rows(&Pill::Brightness(10), 20);
    let two = rows(&Pill::Brightness(20), 20);
    assert_eq!(place(None, &one, Some("DP-1")), Place::Create, "no surface: made");
    assert_eq!(place(Some((&one, Some("DP-1"))), &two, Some("DP-1")), Place::Update, "the same output: updated in place");
    assert_eq!(place(Some((&one, Some("DP-1"))), &two, Some("DP-2")), Place::Move, "new content on a moved focus: moved");
    assert_eq!(place(Some((&one, Some("DP-1"))), &one, Some("DP-2")), Place::Update, "the same row stays where it is");
}
