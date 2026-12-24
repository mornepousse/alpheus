//! Tests of the session bus's wiring: who opens the connection, the idle claims, and the order of
//! the fan-out.
use super::*;
use alpheus_sources::session::tray::item_key::ItemKey;

#[test]
fn one_connection_at_most_whoever_asks_first() {
    use Host::*;
    assert_eq!(host(false, true, true), Nothing, "not wanted: nothing");
    assert_eq!(host(true, true, true), OnBus, "the connection is open: joined, never a second one");
    assert_eq!(host(true, false, false), OwnBus, "nobody tried: open one");
    assert_eq!(host(true, false, true), NoBus, "tried and failed or closed: never again");
}

#[test]
fn a_failure_tells_the_appearance_it_stays_dark() {
    assert_eq!(open_failed(BusUser::Appearance, "no session bus (x)"), "appearance: no session bus (x); dark");
    assert_eq!(open_failed(BusUser::Media, "no session bus (x)"), "media: no session bus (x)", "the module is simply not there");
    assert_eq!(open_failed(BusUser::Tray, "no session bus (x)"), "tray: no session bus (x)");
}

#[test]
fn an_idle_callback_is_queued_once_until_it_runs() {
    let mut queued = false;
    assert!(!claim(&mut queued, false), "nothing kept: nothing to queue");
    assert!(claim(&mut queued, true));
    assert!(!claim(&mut queued, true), "already queued");
    queued = false;
    assert!(claim(&mut queued, true), "it ran: the next answers queue another");
}

#[test]
fn a_new_bus_has_no_connection_and_no_timer() {
    let b = BusApp::new();
    assert!(b.conn().is_none());
    assert!(!b.timer.is_armed(), "nothing armed at rest");
}

/// Everything asked at once: the steps that fire, in the order they fire. This is the contract
/// (`BUS_ORDER`), written out a second time on purpose: a reorder fails here.
#[test]
fn bus_order_is_the_documented_order() {
    use BusStep::*;
    let everything = BusOutput {
        redraw: true,
        open_menu: Some(ItemKey { owner: ":1.2".into(), path: "/Item".into() }),
        menu_changed: true,
        close_menu: true,
        bus_closed: true,
        appearance: Some(alpheus_common::theme::mode::Mode::Dark),
        media: Some(None),
        notifications: Some(alpheus_vocab::notify::notify_view::NotifyView { unread: 0, dnd: false, serving: true }),
        bubbles: true,
        user_units: Some(None),
        ..BusOutput::default()
    };
    let fired: Vec<BusStep> = BUS_ORDER.into_iter().filter(|s| s.wanted(&everything, true)).collect();
    assert_eq!(
        fired,
        [
            Closed,
            Portal,
            Media,
            Notifications,
            UserUnits,
            Bubbles,
            TrayIcons,
            MenuGone,
            MenuClosed,
            MenuOpen,
            MenuChanged,
            MediaPopup,
            Panel,
            Sync
        ]
    );
    let position = |s: BusStep| BUS_ORDER.iter().position(|x| *x == s).unwrap();
    assert!(position(Notifications) < position(Bubbles), "the view says what to show");
    assert!(position(MenuClosed) < position(MenuOpen), "a close before an open: the open's request is never ended by the old close");
    assert!(position(Closed) < position(Portal), "a closed bus is dropped before anything reads it");
    assert_eq!(BUS_ORDER.len(), 14);
}

#[test]
fn a_quiet_output_runs_only_the_refreshes() {
    let fired: Vec<BusStep> = BUS_ORDER.into_iter().filter(|s| s.wanted(&BusOutput::default(), true)).collect();
    assert_eq!(fired, [BusStep::MediaPopup, BusStep::Panel, BusStep::Sync]);
}

#[test]
fn a_menu_step_waits_for_a_menu() {
    let closing = BusOutput { close_menu: true, bus_closed: true, ..BusOutput::default() };
    assert!(BusStep::MenuClosed.wanted(&closing, true) && BusStep::MenuGone.wanted(&closing, true));
    assert!(!BusStep::MenuClosed.wanted(&closing, false) && !BusStep::MenuGone.wanted(&closing, false), "no menu: nothing to end");
}

/// `watch_fd` failing after a successful connection must not log the same line as
/// `SessionBus::session()` itself failing, which would hide which step broke.
#[test]
fn watch_fd_failing_says_which_step_broke_not_no_session_bus() {
    let boom = std::io::Error::other("boom");
    let connect = open_failed(BusUser::Tray, &no_session_bus(&boom));
    let watch = open_failed(BusUser::Tray, &watch_fd_failed(&boom));
    assert_ne!(connect, watch, "two different steps must not share one line");
    assert!(connect.contains("no session bus"), "{connect:?}");
    assert!(!watch.contains("no session bus"), "the bus did connect: {watch:?}");
    assert!(watch.contains("fd"), "names the step that failed: {watch:?}");
    assert!(!connect.contains("boom") && !watch.contains("boom"), "an error's text can quote a path: {connect:?} {watch:?}");
}

/// A step that panics loses its own update, never the next steps' nor the bar's.
#[test]
fn a_panicking_step_skips_only_itself() {
    let mut out = BusOutput::default();
    let mut ran = Vec::new();
    through(&BUS_ORDER, &mut out, true, |step, _| {
        if step == BusStep::Panel {
            panic!("a step's bug");
        }
        ran.push(step);
    });
    let expected: Vec<BusStep> = BUS_ORDER.into_iter().filter(|s| s.wanted(&BusOutput::default(), true) && *s != BusStep::Panel).collect();
    assert_eq!(ran, expected);
    assert!(ran.contains(&BusStep::Sync), "the steps after the panic still run");
}
