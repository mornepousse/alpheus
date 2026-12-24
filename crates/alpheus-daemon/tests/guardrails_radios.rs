//! The radio readers' guardrails, read from `alpheus-common`'s sources: the sysfs readers only
//! read and never panic. Separate from `guardrails.rs`, which sits at its ceiling; the scanners
//! are the same (`support/code.rs`).

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::production_code;

/// Files of `alpheus-common/src`, labelled `alpheus-common/<name>`; an unreadable one fails.
fn common_sources(names: &[&str]) -> Vec<(String, String)> {
    let read = |n: &str| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-common/src").join(n));
    names.iter().map(|n| (format!("alpheus-common/{n}"), read(n).unwrap_or_else(|e| panic!("{n}: {e}")))).collect()
}

/// The sysfs readers of the keyboard backlight and the radios, which live in `alpheus-common`
/// since the control center reads them too: `common_sources` fails on a file that is gone, so a
/// rename cannot take one out of the checks in silence.
const RADIO_READERS: &[&str] = &[
    "radios/sysfs.rs",
    "radios/kbd_backlight/mod.rs",
    "radios/kbd_backlight/reread.rs",
    "radios/rfkill/mod.rs",
    "radios/rfkill/airplane.rs",
    "radios/rfkill/kind.rs",
    "radios/rfkill/radio.rs",
];

/// The radio readers read sysfs and decide, nothing else: no file written, nothing created, no raw
/// system call; and, through `NO_THREAD_NOR_COMMAND`, no command run (brightnessctl and rfkill go
/// through the panel's `QuickAction`, never from here). Production code only.
#[test]
fn the_radio_readers_only_read() {
    let files = common_sources(RADIO_READERS);
    assert_eq!(files.len(), RADIO_READERS.len());
    for (name, t) in files {
        let prod = production_code(&t);
        for never in [
            "fs::write",
            "OpenOptions",
            "File::create",
            "File::options(",
            "set_permissions",
            "remove_file",
            "create_dir",
            "fs::rename",
            "fs::copy",
            "libc::",
            "unsafe",
        ] {
            assert!(!prod.contains(never), "{never} in {name}: the radio readers only read");
        }
    }
}

/// No panic in the radio readers' production code, whatever sysfs says.
#[test]
fn the_radio_readers_have_no_panicking_path() {
    for (name, t) in common_sources(RADIO_READERS) {
        let production = production_code(&t);
        for p in [".expect(", ".unwrap()", "panic!("] {
            assert!(!production.contains(p), "{p} in {name}'s production code");
        }
    }
}
