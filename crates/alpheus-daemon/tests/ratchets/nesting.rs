//! How deep a function's code is indented: a function nests at most 4 blocks deep. A block is
//! any `{ … }` (an `if`, a loop, a `match`, a match arm's block, a closure, a `unsafe` block), and
//! a line's depth is the brace depth at the start of the line, below the function's own body
//! (statements of the body itself are depth 0). That is what the reader sees as indentation: a
//! `match` is one level and the block of an arm is the next; a struct literal or a closure that
//! opens and closes on one line adds nothing, and parentheses, brackets and method chains add
//! nothing either. A line that begins with `}` sits at its opener's depth. A function over the
//! ceiling today is listed at its depth and only shrinks; a new one fails and is cut into named
//! steps. See docs/STYLE.md, rule 2.

use super::functions::spans;
use super::listed::{Found, compare};
use super::{all_production_files, blanked, production_code};

/// A function nests at most this many blocks below its body.
const CEILING: usize = 4;
/// A listed depth may sit this far above the real one (none: depths are small and exact).
const SLACK: usize = 0;

/// Production functions deeper than the ceiling (`workspace path::name`, depth).
const DEEP: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app/input.rs::key_save", 5),
    ("crates/alpheus-center/src/app/input.rs::key_palette", 5),
    ("crates/alpheus-center/src/app/mod.rs::set_slider", 5),
    ("crates/alpheus-center/src/app/settings/picker.rs::key_app_picker", 5),
    ("crates/alpheus-center/src/app/worker.rs::coalesce", 5),
    ("crates/alpheus-center/src/app/worker.rs::spawn_with", 5),
    ("crates/alpheus-center/src/ui/network.rs::rows", 5),
    ("crates/alpheus-common/src/backends/sound.rs::parse_status", 5),
    ("crates/alpheus-common/src/displays/profiles.rs::to_toml", 5),
    ("crates/alpheus-common/src/displays/profiles.rs::assign", 5),
    ("crates/alpheus-common/src/exec/capture.rs::read_loop", 5),
    ("crates/alpheus-common/src/text.rs::clean_line", 8),
    ("crates/alpheus-daemon/src/config/bindings.rs::check_bindings", 5),
    ("crates/alpheus-daemon/src/features/captures/deliver.rs::save", 5),
    ("crates/alpheus-daemon/src/features/clipboard/control.rs::voice_advance", 5),
    ("crates/alpheus-daemon/src/features/displays/control.rs::evaluate", 6),
    ("crates/alpheus-daemon/src/features/displays/wlr.rs::event", 5),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs::groups", 5),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs::list", 5),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs::exec_argv", 5),
    ("crates/alpheus-daemon/src/features/launcher/host.rs::request_now", 5),
    ("crates/alpheus-daemon/src/features/launcher/scan.rs::scan_apps_capped", 5),
    ("crates/alpheus-daemon/src/features/launcher/surface.rs::launcher_pointer", 5),
    ("crates/alpheus-daemon/src/features/launcher/surface/open.rs::prepare_builtin", 5),
    ("crates/alpheus-daemon/src/features/launcher/surface/open.rs::activate", 5),
    ("crates/alpheus-daemon/src/features/launcher/tools/app.rs::tools_start", 6),
    ("crates/alpheus-daemon/src/features/media/mod.rs::apply", 5),
    ("crates/alpheus-daemon/src/features/notes/surface.rs::notes_pointer", 6),
    ("crates/alpheus-daemon/src/features/notify/mod.rs::arm", 5),
    ("crates/alpheus-daemon/src/features/portal/app.rs::portal_feed", 5),
    ("crates/alpheus-daemon/src/features/quick/bt_app.rs::bt_readable", 6),
    ("crates/alpheus-daemon/src/features/quick/spawn.rs::log_spawn", 5),
    ("crates/alpheus-daemon/src/features/shield/usb.rs::tokens", 6),
    ("crates/alpheus-daemon/src/features/wallpaper/app.rs::dir_changed", 5),
    ("crates/alpheus-daemon/src/features/wallpaper/decode.rs::frame_sampling", 5),
    ("crates/alpheus-daemon/src/link.rs::dispatch", 5),
    ("crates/alpheus-daemon/src/painter.rs::cell_backgrounds", 5),
    ("crates/alpheus-daemon/src/painter/decorations.rs::icon_inks", 5),
    ("crates/alpheus-daemon/src/painter/decorations.rs::dots", 5),
    ("crates/alpheus-daemon/src/painter/surfaces.rs::overlay", 5),
    ("crates/alpheus-daemon/src/segments.rs::resources", 5),
    ("crates/alpheus-daemon/src/session_bus/menu_session.rs::answer", 5),
    ("crates/alpheus-daemon/src/session_bus/watcher.rs::handle", 6),
    ("crates/alpheus-daemon/src/sources/dbus/bt_act.rs::drain", 5),
    ("crates/alpheus-daemon/src/sources/dbus/run.rs::run_supervised", 6),
    ("crates/alpheus-daemon/src/sources/hypr.rs::session", 6),
    ("crates/alpheus-daemon/src/sources/resources/mod.rs::sample_at", 6),
    ("crates/alpheus-keyring-prompt/src/app.rs::ask_for_turn", 5),
    ("crates/alpheus-keyring-prompt/src/bus.rs::read", 5),
    ("crates/alpheus-paint/src/pixels.rs::blit_scaled", 5),
    ("crates/alpheus-pinentry/src/app.rs::ask_for_turn", 5),
    ("crates/alpheus-polkit-prompt/src/identities.rs::users", 5),
];

/// The deepest line of every function of a file, in order of appearance: (name, depth).
pub fn depths(text: &str) -> Vec<(String, usize)> {
    let view = blanked(&production_code(text));
    let b = view.as_bytes();
    let before = depth_before(b);
    spans(&view)
        .into_iter()
        .map(|f| {
            let base = before[f.open] + 1;
            let mut deepest = 0;
            for (at, _) in view[f.open..f.close].match_indices('\n') {
                let line = f.open + at + 1;
                let Some(first) = b[line..f.close].iter().position(|c| !c.is_ascii_whitespace()).map(|p| line + p) else { continue };
                if b[line..first].contains(&b'\n') {
                    continue;
                }
                let depth = before[first] - usize::from(b[first] == b'}');
                deepest = deepest.max(depth.saturating_sub(base));
            }
            (view[f.name_start..f.name_end].to_string(), deepest)
        })
        .collect()
}

/// The brace depth before each byte.
fn depth_before(b: &[u8]) -> Vec<usize> {
    let mut depth = 0usize;
    b.iter()
        .map(|c| {
            let here = depth;
            match c {
                b'{' => depth += 1,
                b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            here
        })
        .collect()
}

fn measured() -> Found {
    let mut found: Found = Vec::new();
    for (rel, text) in all_production_files() {
        for (name, n) in depths(&text) {
            let key = format!("{rel}::{name}");
            match found.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = entry.1.max(n),
                None if n > CEILING => found.push((key, n)),
                None => {}
            }
        }
    }
    found.retain(|(_, n)| *n > CEILING);
    found
}

#[test]
fn no_function_nests_deeper_than_the_ceiling() {
    let advice = "extract a named step: the inner block becomes a function with a name that says what it does";
    let (over, _) = compare(&measured(), DEEP, CEILING, SLACK, advice);
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_nesting_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), DEEP, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn depth_is_the_indentation_below_the_body() {
    let text = "fn flat() {\n    let a = Foo { x: 1 };\n    let b = v.iter().map(|x| { x }).count();\n}\nfn deep() {\n    if a {\n        for x in y {\n            match x {\n                A => {\n                    z();\n                }\n            }\n        }\n    }\n}\n";
    assert_eq!(depths(text), [("flat".to_string(), 0), ("deep".to_string(), 4)]);
}

#[test]
fn a_closing_brace_sits_at_its_openers_depth() {
    let text = "fn e() {\n    if a {\n        if b {\n            if c {\n                if d {\n                }\n            }\n        }\n    }\n}\n";
    assert_eq!(depths(text), [("e".to_string(), 3)]);
}

#[test]
fn a_brace_in_a_string_a_comment_or_a_test_item_adds_no_depth() {
    let text = "fn a() {\n    let s = \"{{{{{\";\n    // {{{{{\n    if x {\n        y();\n    }\n}\n#[cfg(test)]\nmod tests {\n    fn t() { if a { if b { if c { if d { if e {\n e(); } } } } } }\n}\n";
    assert_eq!(depths(text), [("a".to_string(), 1)]);
}

#[test]
fn a_method_in_an_impl_is_measured_from_its_own_body() {
    let text = "impl A {\n    fn m(&self) {\n        if a {\n            b();\n        } else {\n            c();\n        }\n    }\n}\n";
    assert_eq!(depths(text), [("m".to_string(), 1)]);
}
