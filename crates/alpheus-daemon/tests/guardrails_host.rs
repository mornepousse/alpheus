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
    let pointer = src("wayland/pointer.rs");
    let fire = function_body(&pointer, "pub(crate) fn hover_fire(");
    assert!(fire.contains("app.popup.host().current().is_some()"), "a waiting ask is not replaced: {fire}");
    let menu = src("features/tray/menu_app/mod.rs");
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
    let startup = src("startup/mod.rs");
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
