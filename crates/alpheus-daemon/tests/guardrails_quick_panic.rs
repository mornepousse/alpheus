//! The quick panel's no-panic guardrail, read from the daemon's sources. Separate from `guardrails.rs`,
//! which sits at its ceiling; the scanners are the same (`support/code.rs`, `support/files.rs`).

#[path = "support/code.rs"]
mod code;
use code::production_code;
#[path = "support/files.rs"]
mod files;
use files::{assert_listed, common_sources, listed, production_sources as source_files};

/// No panic in the panel's production code.
#[test]
fn the_quick_panel_has_no_panicking_path() {
    let files = source_files();
    let names = listed(
        "features/quick",
        &[],
        [
            "features/quick/mod.rs",
            "features/quick/rows.rs",
            "features/quick/keys.rs",
            "features/quick/follow.rs",
            "features/quick/draw.rs",
            "features/quick/types.rs",
            "features/quick/bt/input.rs",
            "features/quick/app/mod.rs",
            "features/quick/app/out.rs",
            "features/quick/app/center.rs",
            "features/quick/dnd_read.rs",
            "features/quick/spawn.rs",
            "features/quick/taken.rs",
            "features/quick/wifi/mod.rs",
            "features/quick/wifi/attempt.rs",
            "features/quick/wifi/rows.rs",
            "features/quick/app/wifi_follow/mod.rs",
            "features/quick/bt/mod.rs",
            "features/quick/vpn/mod.rs",
            "features/quick/dnd.rs",
            "features/quick/battery/mod.rs",
            "features/quick/shield/mod.rs",
            "features/quick/more.rs",
            "alpheus-bar/session.rs",
            "features/quick/bt_app.rs",
        ],
    );
    assert_listed(&names, "features/quick/wifi", &[]);
    for name in names {
        let t = &files.iter().find(|(p, _)| p == name).unwrap_or_else(|| panic!("{name}")).1;
        let production = production_code(t);
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
    for (n, t) in common_sources(&["toggle_state.rs", "dnd_choices.rs", "quick_argv.rs", "power_menu.rs"]) {
        assert!([".expect(", ".unwrap()", "panic!("].iter().all(|p| !production_code(&t).contains(p)), "a panic in {n}");
    }
}
