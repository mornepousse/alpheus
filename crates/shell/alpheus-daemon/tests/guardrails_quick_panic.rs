//! The quick panel's no-panic guardrail, read from the daemon's sources. Separate from `guardrails.rs`,
//! which sits at its ceiling; the scanners are the same (`support/code.rs`, `support/files.rs`).

#[path = "support/code.rs"]
mod code;
use code::production_code;
#[path = "support/files.rs"]
mod files;
use files::{common_sources, listed, production_sources as source_files};

/// No panic in the panel's production code.
#[test]
fn the_quick_panel_has_no_panicking_path() {
    let files = source_files();
    let names = listed(
        "features/quick",
        &[],
        [
            "alpheus-quick/lib.rs",
            "alpheus-quick/panel/mod.rs",
            "alpheus-quick/layout/mod.rs",
            "alpheus-quick/details/mod.rs",
            "alpheus-quick/panel/quick/mod.rs",
            "alpheus-quick/panel/quick/pace.rs",
            "alpheus-quick/panel/quick/commands.rs",
            "alpheus-quick/panel/quick/due.rs",
            "alpheus-quick/panel/quick/setters.rs",
            "alpheus-quick/panel/quick/view.rs",
            "alpheus-quick/layout/row.rs",
            "alpheus-quick/layout/line.rs",
            "alpheus-quick/layout/table.rs",
            "alpheus-quick/panel/quick/keys.rs",
            "alpheus-quick/panel/quick/pointer.rs",
            "alpheus-quick/panel/quick/follow.rs",
            "alpheus-quick/layout/draw.rs",
            "alpheus-quick/panel/backlight.rs",
            "alpheus-quick/panel/due.rs",
            "alpheus-quick/panel/focus.rs",
            "alpheus-quick/panel/live.rs",
            "alpheus-quick/panel/question.rs",
            "alpheus-quick/panel/quick_action.rs",
            "alpheus-quick/details/bt/input.rs",
            "features/quick/app/mod.rs",
            "features/quick/app/act.rs",
            "features/quick/app/open.rs",
            "features/quick/app/out.rs",
            "features/quick/app/center.rs",
            "alpheus-quick/panel/dnd_read.rs",
            "features/quick/spawn.rs",
            "alpheus-quick/panel/taken.rs",
            "alpheus-quick/details/wifi/mod.rs",
            "alpheus-quick/details/wifi/network.rs",
            "alpheus-quick/details/wifi/secret.rs",
            "alpheus-quick/details/wifi/attempt.rs",
            "alpheus-quick/details/wifi/field.rs",
            "alpheus-quick/details/wifi/kind.rs",
            "alpheus-quick/details/wifi/outcome.rs",
            "alpheus-quick/details/wifi/pick.rs",
            "alpheus-quick/details/wifi/rows.rs",
            "alpheus-quick/details/wifi/listing.rs",
            "alpheus-quick/details/wifi/state.rs",
            "alpheus-quick/details/wifi/connect/mod.rs",
            "alpheus-quick/details/wifi/connect/keys.rs",
            "alpheus-quick/details/wifi/connect/typing.rs",
            "features/quick/app/wifi_follow.rs",
            "alpheus-quick/details/bt/mod.rs",
            "alpheus-quick/details/bt/action.rs",
            "alpheus-quick/details/bt/code.rs",
            "alpheus-quick/details/bt/order.rs",
            "alpheus-quick/details/bt/step.rs",
            "alpheus-quick/details/bt/calls.rs",
            "alpheus-quick/details/bt/detail.rs",
            "alpheus-quick/details/bt/pairing.rs",
            "alpheus-quick/details/bt/rows.rs",
            "alpheus-quick/details/bt/timing.rs",
            "alpheus-quick/details/vpn/mod.rs",
            "alpheus-quick/details/vpn/detail.rs",
            "alpheus-quick/details/vpn/attempt.rs",
            "alpheus-quick/details/vpn/listed.rs",
            "alpheus-quick/details/vpn/outcome.rs",
            "alpheus-quick/details/vpn/pick.rs",
            "alpheus-quick/details/dnd.rs",
            "alpheus-quick/details/battery.rs",
            "alpheus-quick/details/shield/mod.rs",
            "alpheus-quick/details/shield/listing.rs",
            "alpheus-quick/panel/more.rs",
            "alpheus-bar/launch/session.rs",
            "alpheus-bar/launch/confirm.rs",
            "features/quick/bt_app.rs",
            "features/quick/mod.rs",
        ],
    );
    for name in names {
        let t = &files.iter().find(|(p, _)| p == name).unwrap_or_else(|| panic!("{name}")).1;
        let production = production_code(t);
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
    for (n, t) in common_sources(&[
        "config/toggle_state.rs",
        "alpheus-ipc/dnd/choices.rs",
        "alpheus-ipc/radios/quick_argv.rs",
        "alpheus-ipc/config/power_menu/mod.rs",
        "alpheus-ipc/config/power_menu/entry.rs",
    ]) {
        assert!([".expect(", ".unwrap()", "panic!("].iter().all(|p| !production_code(&t).contains(p)), "a panic in {n}");
    }
}
