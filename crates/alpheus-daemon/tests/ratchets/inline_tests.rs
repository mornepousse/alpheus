//! The inline `#[cfg(test)] mod name { … }` of a production file holds at most 80 lines; past
//! that the tests live in `name/tests.rs` or a `tests/` folder. A file over the ceiling today is
//! listed with the lines of its inline test modules and only shrinks. See docs/STYLE.md, rule 8.

use super::listed::{Found, compare};
use super::{all_production_files, blanked};

/// A file's inline test modules hold at most this many lines in all.
const CEILING: usize = 80;
/// How far a listed figure may sit above the real one before the entry must be lowered.
const SLACK: usize = 10;

/// Production files whose inline test modules hold more than the ceiling (workspace path, lines).
const OVER: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app/action.rs", 110),
    ("crates/alpheus-center/src/app/keymap.rs", 108),
    ("crates/alpheus-center/src/app/mouse.rs", 261),
    ("crates/alpheus-center/src/app/run.rs", 408),
    ("crates/alpheus-center/src/external_tools.rs", 229),
    ("crates/alpheus-center/src/theme.rs", 201),
    ("crates/alpheus-center/src/theme_file.rs", 303),
    ("crates/alpheus-center/src/ui/controls.rs", 129),
    ("crates/alpheus-center/src/ui/shape.rs", 163),
    ("crates/alpheus-common/src/backends/bluetooth.rs", 155),
    ("crates/alpheus-common/src/backends/diagnostics.rs", 337),
    ("crates/alpheus-common/src/backends/displays.rs", 86),
    ("crates/alpheus-common/src/backends/energy.rs", 196),
    ("crates/alpheus-common/src/backends/network.rs", 230),
    ("crates/alpheus-common/src/backends/notifications.rs", 151),
    ("crates/alpheus-common/src/backends/power.rs", 299),
    ("crates/alpheus-common/src/backends/settings.rs", 119),
    ("crates/alpheus-common/src/backends/sound.rs", 90),
    ("crates/alpheus-common/src/config.rs", 111),
    ("crates/alpheus-common/src/config/terminals.rs", 93),
    ("crates/alpheus-common/src/diagnostics/query.rs", 112),
    ("crates/alpheus-common/src/displays/geometry.rs", 219),
    ("crates/alpheus-common/src/displays/mod.rs", 91),
    ("crates/alpheus-common/src/displays/wire.rs", 184),
    ("crates/alpheus-common/src/exec/fake.rs", 249),
    ("crates/alpheus-common/src/radios/kbd_backlight.rs", 137),
    ("crates/alpheus-common/src/radios/rfkill.rs", 98),
    ("crates/alpheus-common/src/scope.rs", 120),
    ("crates/alpheus-common/src/theme/mod.rs", 209),
    ("crates/alpheus-common/src/toggle_state.rs", 124),
    ("crates/alpheus-daemon/src/background.rs", 152),
    ("crates/alpheus-daemon/src/backlight.rs", 129),
    ("crates/alpheus-daemon/src/bar_pointer.rs", 92),
    ("crates/alpheus-daemon/src/clock.rs", 103),
    ("crates/alpheus-daemon/src/compositor/hypr.rs", 258),
    ("crates/alpheus-daemon/src/compositor/mango.rs", 366),
    ("crates/alpheus-daemon/src/compositor/sway.rs", 457),
    ("crates/alpheus-daemon/src/features/battery/alert.rs", 118),
    ("crates/alpheus-daemon/src/features/battery/bus.rs", 213),
    ("crates/alpheus-daemon/src/features/calendar/mod.rs", 195),
    ("crates/alpheus-daemon/src/features/captures/screencopy.rs", 149),
    ("crates/alpheus-daemon/src/features/clipboard/app.rs", 184),
    ("crates/alpheus-daemon/src/features/clipboard/control.rs", 109),
    ("crates/alpheus-daemon/src/features/launcher/sources.rs", 174),
    ("crates/alpheus-daemon/src/features/notes/app.rs", 198),
    ("crates/alpheus-daemon/src/features/notes/keys.rs", 111),
    ("crates/alpheus-daemon/src/features/notify/bubbles.rs", 214),
    ("crates/alpheus-daemon/src/features/power/app.rs", 195),
    ("crates/alpheus-daemon/src/features/privacy/camera.rs", 340),
    ("crates/alpheus-daemon/src/features/quick/bt_app.rs", 143),
    ("crates/alpheus-daemon/src/grid.rs", 249),
    ("crates/alpheus-daemon/src/keys.rs", 162),
    ("crates/alpheus-daemon/src/list.rs", 127),
    ("crates/alpheus-daemon/src/log.rs", 88),
    ("crates/alpheus-daemon/src/painter/blocks.rs", 154),
    ("crates/alpheus-daemon/src/placement.rs", 156),
    ("crates/alpheus-daemon/src/retired.rs", 114),
    ("crates/alpheus-daemon/src/session.rs", 110),
    ("crates/alpheus-daemon/src/session_bus/host.rs", 114),
    ("crates/alpheus-daemon/src/session_bus/hover.rs", 226),
    ("crates/alpheus-daemon/src/session_bus/icons.rs", 279),
    ("crates/alpheus-daemon/src/session_bus/watcher.rs", 271),
    ("crates/alpheus-daemon/src/sources/dbus/bt.rs", 264),
    ("crates/alpheus-daemon/src/sources/dbus/network.rs", 114),
    ("crates/alpheus-daemon/src/sources/dbus/props.rs", 95),
    ("crates/alpheus-daemon/src/sources/hypr.rs", 175),
    ("crates/alpheus-daemon/src/sources/mango.rs", 279),
    ("crates/alpheus-daemon/src/sources/sway.rs", 127),
    ("crates/alpheus-daemon/src/state.rs", 322),
    ("crates/alpheus-daemon/src/state_file.rs", 389),
    ("crates/alpheus-daemon/src/sys.rs", 82),
    ("crates/alpheus-lock/src/auth.rs", 378),
    ("crates/alpheus-lock/src/field.rs", 263),
    ("crates/alpheus-lock/src/instance.rs", 154),
    ("crates/alpheus-lock/src/layout.rs", 88),
    ("crates/alpheus-lock/src/pam.rs", 147),
    ("crates/alpheus-lock/src/screen.rs", 208),
    ("crates/alpheus-lock/src/secret.rs", 193),
    ("crates/alpheus-lock/src/wire.rs", 84),
    ("crates/alpheus-paint/src/fonts.rs", 95),
    ("crates/alpheus-paint/src/pixels.rs", 123),
];

/// The inline test modules of a blanked text: the byte range from the `#[cfg(test)]` marker to
/// the closing brace of each. A `#[cfg(test)] mod name;` (a file of its own) and a `#[cfg(test)]`
/// function are not inline modules.
pub fn inline_modules(view: &str) -> Vec<(usize, usize)> {
    let b = view.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = view[from..].find("#[cfg(test)]").map(|i| from + i) {
        from = at + "#[cfg(test)]".len();
        let Some(start) = module_start(view, from) else { continue };
        let Some(open) = view[start..].find(['{', ';']).map(|i| start + i).filter(|i| b[*i] == b'{') else { continue };
        let close = super::functions::close_of(b, open);
        out.push((at, close + 1));
        from = close;
    }
    out
}

/// The lines of the inline test modules of a file, the `mod` line to its closing brace, summed.
pub fn inline_test_lines(text: &str) -> usize {
    let view = blanked(text);
    let b = view.as_bytes();
    inline_modules(&view)
        .into_iter()
        .map(|(at, end)| {
            let mod_line = at + view[at..].find("mod ").unwrap_or(0);
            1 + b[mod_line..end - 1].iter().filter(|c| **c == b'\n').count()
        })
        .sum()
}

/// Where the `mod` keyword of the item that follows an attribute sits, if the item is a module.
fn module_start(view: &str, mut at: usize) -> Option<usize> {
    let mut rest = view[at..].trim_start();
    while rest.starts_with("#[") {
        rest = rest[rest.find(']')? + 1..].trim_start();
    }
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.strip_prefix(|c| c == '(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start();
    }
    at = view.len() - rest.len();
    rest.starts_with("mod ").then_some(at)
}

fn measured() -> Found {
    all_production_files().iter().map(|(rel, text)| (rel.clone(), inline_test_lines(text))).filter(|(_, n)| *n > CEILING).collect()
}

#[test]
fn a_file_s_inline_tests_hold_at_most_the_ceiling() {
    let (over, _) = compare(&measured(), OVER, CEILING, SLACK, "move the tests to `<module>/tests.rs`");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_inline_test_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), OVER, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn an_inline_module_is_measured_from_its_mod_line_to_its_closing_brace() {
    let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    // } in a comment\n    fn t() { let s = \"}\"; }\n}\n#[cfg(test)]\nmod fake;\n#[cfg(test)]\nfn only_in_tests() {\n}\n#[cfg(test)]\npub(crate) mod more {\n}\n";
    assert_eq!(inline_test_lines(text), 4 + 2);
}
