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
            "alpheus-quick/layout/rows.rs",
            "alpheus-quick/layout/table.rs",
            "alpheus-quick/panel/quick/keys.rs",
            "alpheus-quick/panel/quick/follow.rs",
            "alpheus-quick/layout/draw.rs",
            "alpheus-quick/panel/types.rs",
            "alpheus-quick/details/bt/input.rs",
            "features/quick/app/mod.rs",
            "features/quick/app/out.rs",
            "features/quick/app/center.rs",
            "alpheus-quick/panel/dnd_read.rs",
            "features/quick/spawn.rs",
            "alpheus-quick/panel/taken.rs",
            "alpheus-quick/details/wifi/mod.rs",
            "alpheus-quick/details/wifi/attempt.rs",
            "alpheus-quick/details/wifi/rows.rs",
            "features/quick/app/wifi_follow/mod.rs",
            "alpheus-quick/details/bt/mod.rs",
            "alpheus-quick/details/vpn.rs",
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
    for (n, t) in common_sources(&["toggle_state.rs", "dnd_choices.rs", "quick_argv.rs", "power_menu.rs"]) {
        assert!([".expect(", ".unwrap()", "panic!("].iter().all(|p| !production_code(&t).contains(p)), "a panic in {n}");
    }
}
