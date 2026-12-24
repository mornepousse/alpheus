//! The popup and overlay host and its owners (`shell/host`, the applier): the rules the owners keep
//! around it, read in the source. Separate from `guardrails.rs`, which sits at its ceiling.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};

fn src(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    production_code_without_comments(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// An overlay's fallible part (its shared-memory pool) is made before the ask that closes anything: a
/// launcher, a notepad, a selector or a picker that cannot open closes nothing, and none closes the
/// others itself: the host does.
#[test]
fn an_overlay_makes_its_pool_before_it_closes_anything() {
    for (file, open, pool_call, kind) in [
        ("features/launcher/surface/mod.rs", "pub fn launcher_open(", "SlotPool::new(", "OverlayKind::Launcher"),
        ("features/notes/surface.rs", "fn notes_open(", "notes_pool(", "OverlayKind::Notes"),
        ("features/captures/select_app/mod.rs", "pub(crate) fn select_open(", "SlotPool::new(", "OverlayKind::Select"),
        ("features/captures/pick_app/mod.rs", "pub(crate) fn pick_open(", "SlotPool::new(", "OverlayKind::Pick"),
    ] {
        let code = src(file);
        let body = function_body(&code, open);
        let (pool, ask) = (body.find(pool_call), body.find("self.ask_open_now("));
        assert!(matches!((pool, ask), (Some(p), Some(a)) if p < a), "{file}: the pool before the ask: {body}");
        assert!(body.contains(&format!("OpenAsk::Overlay({kind})")), "{file}: asks as {kind}: {body}");
        for closing in ["_close(", "popup_close("] {
            assert!(!body.contains(closing), "{file}: the host closes the others, never the opener ({closing}): {body}");
        }
    }
}

/// An answer's owner is called under a guard: a panic costs that answer, never the loop.
#[test]
fn the_answers_owners_are_called_under_a_guard() {
    let code = src("shell/popup/applier.rs");
    let body = function_body(&code, "pub(crate) fn route_answers(");
    assert!(body.contains("guarded(\"host answer\""), "{body}");
}

/// A tooltip is an ask of the lowest rank: `hover_fire` leaves a waiting ask alone, `Prepare`
/// withdraws it when the pointer left, and its owner never outlives its ask.
#[test]
fn a_tooltip_asks_last_and_is_withdrawn_with_its_pointer() {
    let pointer = src("wayland/input/pointer.rs");
    let fire = function_body(&pointer, "pub(crate) fn hover_fire(");
    assert!(fire.contains("app.popup.host().current().is_some()"), "a waiting ask is not replaced: {fire}");
    let menu = src("features/tray/menu_app.rs");
    let refused = function_body(&menu, "pub(crate) fn tooltip_refused(");
    assert!(refused.contains("tooltip_owner = None") && !refused.contains("Superseded"), "{refused}");
    let applier = src("shell/popup/applier.rs");
    let prepare = function_body(&applier, "fn prepare(");
    assert!(prepare.contains("PopupKind::Tooltip") && prepare.contains("self.hover.target().is_none()"), "{prepare}");
}

/// A quick panel superseded by anything but another panel closes: no tap, sound scope or shield
/// listing is left behind.
#[test]
fn a_superseded_quick_ask_closes_unless_a_panel_took_its_place() {
    let quick = src("features/quick/app/mod.rs");
    let refused = function_body(&quick, "pub(crate) fn refused(");
    assert!(refused.contains("Refusal::Superseded(Asked::Popup(PopupKind::Module(ModulePopup::Quick)))"), "{refused}");
    let applier = src("shell/popup/applier.rs");
    let routed = function_body(&applier, "pub(crate) fn route_answers(");
    assert!(routed.contains("self.quick.refused(why)") && routed.contains("self.quick_closed()"), "{routed}");
}

/// The loop pass ends with the host settled and its answers routed, again while they asked anew:
/// no ask an answer left waits for the next event.
#[test]
fn the_loop_settles_the_host_with_its_answers() {
    let startup = ["startup/run/mod.rs", "startup/run/build.rs", "startup/run/pass.rs", "startup/run/read.rs", "startup/run/start.rs"]
        .map(src)
        .concat();
    let body = function_body(&startup, "fn main_loop(");
    assert!(body.contains("host::settle(state, App::route_answers)") && !body.contains("host::refresh("), "{body}");
    let applier = src("shell/popup/applier.rs");
    assert!(function_body(&applier, "pub(crate) fn ask_open_now(").contains("host::settle(self, App::route_answers)"));
}

/// A keyboard the seat removes is told as lost; "released" is the host's own release.
#[test]
fn a_keyboard_the_seat_removes_is_logged_lost_not_released() {
    let keyboard = src("shell/popup/keyboard.rs");
    let lost = function_body(&keyboard, "pub(crate) fn lost(");
    assert!(lost.contains("\"keyboard lost (") && !lost.contains("keyboard released"), "{lost}");
}

/// A close whose owner's flush panicked still tells the owner `closed`: the panel's taps and sound
/// scope go back whatever happened.
#[test]
fn a_failed_close_still_tells_the_owner_closed() {
    let applier = src("shell/popup/applier.rs");
    let fail = function_body(&applier, "fn fail(");
    let (taken, closed) = (fail.find("self.popup.take()"), fail.find("self.module_closed("));
    assert!(matches!((taken, closed), (Some(t), Some(c)) if t < c), "{fail}");
}

/// The host rests unless woken: each owner that changes what is shown (a popup, an overlay) touches
/// the host where it installs or drops it, so `settle` can return at once on a quiet pass.
#[test]
fn what_is_shown_is_told_to_the_host_where_it_changes() {
    for (file, anchor) in [
        ("shell/popup/popups/mod.rs", "pub(super) fn install("),
        ("shell/popup/popups/mod.rs", "pub(super) fn take("),
        ("features/launcher/surface/mod.rs", "pub fn launcher_close("),
        ("features/launcher/host/mod.rs", "fn launcher_fail("),
        ("features/notes/app.rs", "pub(crate) fn notes_close("),
        ("features/notes/app.rs", "fn notes_fail("),
        ("startup/route/outs.rs", "pub(crate) fn map_select("),
        ("startup/route/outs.rs", "pub(crate) fn map_pick("),
    ] {
        let code = src(file);
        let body = function_body(&code, anchor);
        assert!(body.contains("touch()"), "{file} {anchor}: tells the host: {body}");
    }
    // An overlay opens itself once the host answered: the facade tells the host after its settle.
    let applier = src("shell/popup/applier.rs");
    assert!(function_body(&applier, "pub(crate) fn ask_open_now(").contains("touch()"), "the overlays' open tells the host");
}

/// The six module popups and the tray menu only ask: none opens a popup itself, and the table of
/// rows is gone.
#[test]
fn the_module_popups_ask_the_host_and_the_table_is_gone() {
    for (file, toggle) in [
        ("features/media/app.rs", "pub(crate) fn media_toggle("),
        ("features/notify/panel_app.rs", "pub(crate) fn panel_toggle("),
        ("features/power/app.rs", "pub(crate) fn power_toggle("),
        ("features/privacy/app.rs", "pub(crate) fn privacy_toggle("),
        ("features/resources/app.rs", "pub(crate) fn resources_toggle("),
        ("features/timer/app/controls.rs", "pub(crate) fn timer_toggle("),
    ] {
        let code = src(file);
        let body = function_body(&code, toggle);
        assert!(body.contains("ask_open(OpenAsk::popup("), "{file}: asks: {body}");
        assert!(!body.contains("popup_open(") && !body.contains("popup_paint("), "{file}: no facade: {body}");
    }
    let popup = ["mod", "popup_close", "input", "menu_body", "popup_body"].map(|f| src(&format!("shell/popup/{f}.rs"))).concat();
    assert!(!popup.contains("POPUPS"), "the table of rows is gone");
    assert!(!src("shell/popup/open.rs").contains("fn popup_open("), "popup_open is gone");
}

/// Opening the panel marks everything read, but only once it shows: the toggle only asks the host,
/// and the mark is in the answer `Opened` (a refused open, with no shared buffer or no positioner,
/// leaves the count on the bell). Those refusals need a failing compositor or allocator, so the
/// place of the mark is checked in the source.
#[test]
fn the_panel_marks_read_only_after_it_opened() {
    let panel_app = src("features/notify/panel_app.rs");
    let body = function_body(&panel_app, "pub(crate) fn panel_toggle(");
    assert!(body.contains("ask_open("), "panel_toggle asks the host: {body}");
    assert!(!body.contains("mark_read()"), "the toggle never marks read: {body}");
    let applier = src("shell/popup/applier.rs");
    let route = function_body(&applier, "pub(crate) fn route_answers(");
    let panel = route.find("ModulePopup::Panel))) =>").expect("the answer of the panel");
    let read = route.find("mark_read()").expect("route_answers marks read");
    assert_eq!(route.matches("mark_read()").count(), 1, "one mark, on the answer Opened: {route}");
    assert!(route.find("Answer::Opened").is_some_and(|o| o < panel && panel < read), "marked inside the Opened arm of the panel: {route}");
    assert!(read < route.find("Answer::Refused").expect("a refusal arm"), "never in a refusal: {route}");
}

/// The panel's timer follows its view from the open, so a `failed` shown at open (a switch that
/// failed a moment before the panel was reopened) clears at its 4 s: the answer `Opened` syncs it
/// itself, whatever refresh happens to follow.
#[test]
fn the_quick_panels_timer_follows_the_view_from_the_open() {
    let (quick_app, applier) = (src("features/quick/app/act.rs"), src("shell/popup/applier.rs"));
    assert!(
        function_body(&applier, "pub(crate) fn route_answers(").contains("self.quick.timer_sync("),
        "the answer Opened syncs the timer"
    );
    assert!(function_body(&quick_app, "pub(crate) fn quick_refresh(").contains("self.quick.timer_sync("), "quick_refresh syncs it");
}
