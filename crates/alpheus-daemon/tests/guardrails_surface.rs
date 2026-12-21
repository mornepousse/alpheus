//! The guardrail of `alpheus-surface`, which both the bar and the lock run. Separate from
//! `guardrails.rs`, which sits at its ceiling; the scanners are the same (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code;
#[path = "support/files.rs"]
mod files;
use files::files_under;

/// `alpheus-surface` holds code both the bar and the lock run: it starts no thread, watches no fd,
/// runs no command and knows no D-Bus; its one timer is the deadline timer's two `Timer::` calls.
/// Production code only; the daemon's own scans cannot see these files.
#[test]
fn the_surface_crate_carries_no_dbus_thread_or_command() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-surface/src");
    let files = files_under(&src);
    assert!(!files.is_empty(), "alpheus-surface's files were not found");
    for (p, t) in files.iter().filter(|(p, _)| p.file_name().is_some_and(|n| n != "tests.rs" && !p.ends_with("tests/mod.rs"))) {
        let prod = production_code(t);
        for never in [
            "thread::",
            "Generic::new",
            "Executor",
            "actions::run",
            ".stream(",
            "Command::new",
            "spawn(",
            "get_keyboard",
            "keyboard_with_repeat",
            "dbus",
            "ratatui",
        ] {
            assert!(!prod.contains(never), "{never} in {}", p.display());
        }
        let timers = prod.matches("Timer::").count();
        // DeadlineTimer::default() and Timer::from_deadline: a caller's one timer, armed only while a deadline is pending.
        let allowed = if p.ends_with("deadline.rs") { 2 } else { 0 };
        assert_eq!(timers, allowed, "Timer:: in {}: only deadline.rs arms a timer, twice", p.display());
    }
}

/// The surface paints with the 16 roles only (what `the_daemon_paints_with_roles_never_the_legacy_palette`
/// says of the daemon, for the code that left it): the old 7-colour `Palette` is never named.
#[test]
fn the_surface_crate_paints_with_roles_never_the_legacy_palette() {
    let files = files_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-surface/src"));
    for (p, t) in &files {
        assert!(!t.contains("Palette"), "the legacy Palette in {}", p.display());
    }
    assert!(files.len() > 10, "alpheus-surface's sources were not found");
}
