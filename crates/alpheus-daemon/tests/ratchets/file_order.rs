//! The order of a file: constants and statics at the top, before the first function or `impl`,
//! and the inline test module, when there is one, the last item. A file that breaks it is listed
//! with its number of breaks (each constant below a function or `impl`, plus one when something
//! follows the first inline test module) and only shrinks. See docs/STYLE.md, rule 1.

use super::inline_tests::inline_modules;
use super::listed::{Found, compare};
use super::{blanked, production_files};

/// A file breaks the order this many times (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;

/// Production files whose items are out of order (workspace path, breaks).
const OUT_OF_ORDER: &[(&str, usize)] = &[
    ("crates/alpheus-card/src/shell.rs", 1),
    ("crates/alpheus-center/src/app/appearance.rs", 1),
    ("crates/alpheus-center/src/app/displays.rs", 2),
    ("crates/alpheus-center/src/app/foreground.rs", 1),
    ("crates/alpheus-center/src/app/journal.rs", 2),
    ("crates/alpheus-center/src/app/run.rs", 2),
    ("crates/alpheus-center/src/app/settings/rules.rs", 3),
    ("crates/alpheus-center/src/external_tools.rs", 2),
    ("crates/alpheus-center/src/ui/appearance.rs", 10),
    ("crates/alpheus-center/src/ui/appearance/preview.rs", 5),
    ("crates/alpheus-center/src/ui/displays.rs", 1),
    ("crates/alpheus-center/src/ui/home.rs", 7),
    ("crates/alpheus-center/src/ui/journal.rs", 1),
    ("crates/alpheus-center/src/ui/mod.rs", 1),
    ("crates/alpheus-common/src/backends/network.rs", 1),
    ("crates/alpheus-common/src/compositor.rs", 1),
    ("crates/alpheus-common/src/config/terminals.rs", 2),
    ("crates/alpheus-common/src/diagnostics/query.rs", 2),
    ("crates/alpheus-common/src/diagnostics/report/redact.rs", 1),
    ("crates/alpheus-common/src/exec.rs", 2),
    ("crates/alpheus-common/src/launcher_ipc/verbs.rs", 2),
    ("crates/alpheus-common/src/quick_argv.rs", 1),
    ("crates/alpheus-common/src/scope.rs", 1),
    ("crates/alpheus-common/src/settings/keys.rs", 6),
    ("crates/alpheus-common/src/theme/mod.rs", 5),
    ("crates/alpheus-common/src/theme/presets.rs", 17),
    ("crates/alpheus-common/src/theme/settings.rs", 6),
    ("crates/alpheus-common/src/toggle_state.rs", 1),
    ("crates/alpheus-daemon/src/actions.rs", 6),
    ("crates/alpheus-daemon/src/background.rs", 2),
    ("crates/alpheus-daemon/src/clock.rs", 7),
    ("crates/alpheus-daemon/src/compositor/hypr.rs", 1),
    ("crates/alpheus-daemon/src/config.rs", 2),
    ("crates/alpheus-daemon/src/config/bindings.rs", 3),
    ("crates/alpheus-daemon/src/config/captures.rs", 2),
    ("crates/alpheus-daemon/src/config/notify.rs", 5),
    ("crates/alpheus-daemon/src/config/resources.rs", 2),
    ("crates/alpheus-daemon/src/config/timer.rs", 2),
    ("crates/alpheus-daemon/src/features/battery/app.rs", 1),
    ("crates/alpheus-daemon/src/features/battery/bus.rs", 4),
    ("crates/alpheus-daemon/src/features/battery/chip.rs", 4),
    ("crates/alpheus-daemon/src/features/calendar/mod.rs", 6),
    ("crates/alpheus-daemon/src/features/captures/app.rs", 1),
    ("crates/alpheus-daemon/src/features/captures/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/captures/select.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/app.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/control.rs", 2),
    ("crates/alpheus-daemon/src/features/clipboard/offer.rs", 2),
    ("crates/alpheus-daemon/src/features/displays/model.rs", 1),
    ("crates/alpheus-daemon/src/features/displays/wlr.rs", 1),
    ("crates/alpheus-daemon/src/features/hooks/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/calc/units.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/files/preview.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/files/rank.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/files/recent.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/files/xbel.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/matching.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/processes.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/scan.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/tools/app/binds_disk.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/catalog.rs", 8),
    ("crates/alpheus-daemon/src/features/launcher/tools/diag.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/tools/join.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/panel.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/tools/read.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/view/panel.rs", 10),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/files.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/launcher.rs", 1),
    ("crates/alpheus-daemon/src/features/notes/app.rs", 1),
    ("crates/alpheus-daemon/src/features/notes/model.rs", 2),
    ("crates/alpheus-daemon/src/features/notes/tabs.rs", 3),
    ("crates/alpheus-daemon/src/features/notes/view.rs", 2),
    ("crates/alpheus-daemon/src/features/notify/app.rs", 1),
    ("crates/alpheus-daemon/src/features/notify/bubbles.rs", 3),
    ("crates/alpheus-daemon/src/features/portal/app.rs", 1),
    ("crates/alpheus-daemon/src/features/power/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/privacy/app.rs", 1),
    ("crates/alpheus-daemon/src/features/privacy/camera.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/app.rs", 1),
    ("crates/alpheus-daemon/src/features/quick/bt_app.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/rows.rs", 1),
    ("crates/alpheus-daemon/src/features/resources/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/shield/mod.rs", 9),
    ("crates/alpheus-daemon/src/features/timer/app.rs", 2),
    ("crates/alpheus-daemon/src/features/timer/shutdown.rs", 1),
    ("crates/alpheus-daemon/src/features/timer/steps.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/dictation.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/files.rs", 1),
    ("crates/alpheus-daemon/src/features/wallpaper/decode.rs", 1),
    ("crates/alpheus-daemon/src/grid.rs", 1),
    ("crates/alpheus-daemon/src/layout.rs", 2),
    ("crates/alpheus-daemon/src/modules.rs", 2),
    ("crates/alpheus-daemon/src/painter.rs", 1),
    ("crates/alpheus-daemon/src/pipewire/sound.rs", 2),
    ("crates/alpheus-daemon/src/popup.rs", 1),
    ("crates/alpheus-daemon/src/segments.rs", 8),
    ("crates/alpheus-daemon/src/session_bus/bus.rs", 2),
    ("crates/alpheus-daemon/src/session_bus/router.rs", 1),
    ("crates/alpheus-daemon/src/sources/dbus/dbusrs_bus.rs", 6),
    ("crates/alpheus-daemon/src/sources/dbus/signal.rs", 8),
    ("crates/alpheus-daemon/src/sources/dbus/uplink.rs", 1),
    ("crates/alpheus-daemon/src/sources/hypr.rs", 3),
    ("crates/alpheus-daemon/src/sources/mod.rs", 2),
    ("crates/alpheus-daemon/src/sources/resources/mod.rs", 2),
    ("crates/alpheus-daemon/src/sources/resources/net.rs", 2),
    ("crates/alpheus-daemon/src/sources/resources/temp.rs", 3),
    ("crates/alpheus-daemon/src/sources/sway.rs", 1),
    ("crates/alpheus-daemon/src/startup.rs", 1),
    ("crates/alpheus-daemon/src/state_file.rs", 2),
    ("crates/alpheus-daemon/src/system.rs", 9),
    ("crates/alpheus-daemon/src/wayland/clicks.rs", 1),
    ("crates/alpheus-keyring-prompt/src/exchange.rs", 1),
    ("crates/alpheus-launch/src/lib.rs", 5),
    ("crates/alpheus-lock/src/layout.rs", 1),
    ("crates/alpheus-lock/src/pam.rs", 8),
    ("crates/alpheus-paint/src/overlay.rs", 2),
];

/// What a top-level line starts, when it starts an item.
#[derive(PartialEq)]
enum Item {
    Const,
    Logic,
    Other,
}

fn item_of(line: &str) -> Option<Item> {
    if line.starts_with(|c: char| c.is_whitespace() || c == '}' || c == '#' || c == ')' || c == '/') {
        return None;
    }
    let mut rest = line;
    if let Some(r) = rest.strip_prefix("pub") {
        rest = r.strip_prefix('(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start();
    }
    let words: Vec<&str> = rest.split_whitespace().take(3).collect();
    let word = |i: usize| words.get(i).copied().unwrap_or("");
    let is_fn = |w: &str| matches!(w, "fn" | "async" | "unsafe" | "extern");
    Some(match word(0) {
        "const" | "static" if word(1) != "fn" && !(word(1) == "unsafe" && word(2) == "fn") => Item::Const,
        "const" => Item::Logic,
        "impl" | "fn" => Item::Logic,
        w if is_fn(w) => Item::Logic,
        _ => Item::Other,
    })
}

/// The number of breaks of the order in a file's text.
pub fn breaks(text: &str) -> usize {
    let mut view = blanked(text).into_bytes();
    let tests = inline_modules(&String::from_utf8_lossy(&view));
    let first_test = tests.iter().map(|t| t.0).min();
    let mut broken = 0;
    for (start, end) in &tests {
        view[*start..*end].fill(b' ');
    }
    if let Some(at) = first_test {
        broken += usize::from(view[at..].iter().any(|c| !c.is_ascii_whitespace()));
    }
    let view = String::from_utf8_lossy(&view).into_owned();
    let mut depth = 0i32;
    let mut seen_logic = false;
    for line in view.lines() {
        if depth == 0 {
            match item_of(line) {
                Some(Item::Logic) => seen_logic = true,
                Some(Item::Const) if seen_logic => broken += 1,
                _ => {}
            }
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
    }
    broken
}

fn measured() -> Found {
    production_files(None).into_iter().map(|(rel, text)| (rel, breaks(&text))).filter(|(_, n)| *n > CEILING).collect()
}

#[test]
fn no_file_comes_to_break_the_order() {
    let (over, _) = compare(&measured(), OUT_OF_ORDER, CEILING, SLACK, "constants first, the inline tests last");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_order_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), OUT_OF_ORDER, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_constant_after_a_function_or_an_impl_is_a_break() {
    assert_eq!(breaks("const A: u8 = 1;\nstatic B: u8 = 2;\nfn f() {}\n"), 0);
    assert_eq!(breaks("fn f() {}\nconst A: u8 = 1;\n"), 1);
    assert_eq!(breaks("impl X {\n    const IN: u8 = 1;\n}\nconst A: u8 = 1;\npub(crate) static B: u8 = 2;\n"), 2);
    assert_eq!(breaks("fn f() {\n    const LOCAL: u8 = 1;\n}\nconst fn g() {}\n"), 0);
}

#[test]
fn a_comment_or_a_string_never_counts_as_an_item() {
    assert_eq!(breaks("fn f() {\n    let s = \"\n const X: u8 = 1;\n\";\n}\n// fn g() {}\nconst A: u8 = 1;\n"), 1);
    assert_eq!(breaks("// fn g() {}\nconst A: u8 = 1;\n"), 0);
}

#[test]
fn the_inline_test_module_must_be_last() {
    assert_eq!(breaks("fn f() {}\n#[cfg(test)]\nmod tests {\n    const T: u8 = 1;\n}\n"), 0);
    assert_eq!(breaks("#[cfg(test)]\nmod tests {\n}\nfn f() {}\n"), 1);
    assert_eq!(breaks("#[cfg(test)]\nmod tests {\n}\n#[cfg(test)]\nmod more {\n}\n"), 0);
}
