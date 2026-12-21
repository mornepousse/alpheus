//! One important type per file. A type is important when it has an inherent `impl` in its file or
//! its declaration is longer than 15 lines; a file declares one, named for it, and a small type
//! may share the module's `types.rs`. A file with several is listed with the number of important
//! types beyond the first and only shrinks. Whether the one type's file is named after it, and
//! whether a long free function sits beside it, stay review rules: a name is not reliably
//! countable. See docs/STYLE.md, rule 3.

use super::functions::{close_of, is_ident};
use super::listed::{Found, compare};
use super::{blanked, production_code, production_files};

/// A declaration of this many lines or more is important even without an `impl`.
const LONG_TYPE: usize = 16;
/// A file declares at most one important type (so none beyond the first).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;

/// Files with more than one important type (workspace path, types beyond the first).
const CROWDED: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app/action.rs", 3),
    ("crates/alpheus-center/src/app/appearance.rs", 2),
    ("crates/alpheus-center/src/app/diagnostics.rs", 1),
    ("crates/alpheus-center/src/app/item.rs", 1),
    ("crates/alpheus-center/src/app/journal.rs", 2),
    ("crates/alpheus-center/src/app/keymap.rs", 1),
    ("crates/alpheus-center/src/app/mod.rs", 3),
    ("crates/alpheus-center/src/app/report_views.rs", 1),
    ("crates/alpheus-center/src/app/settings.rs", 1),
    ("crates/alpheus-center/src/app/worker.rs", 3),
    ("crates/alpheus-center/src/theme.rs", 1),
    ("crates/alpheus-center/src/ui/appearance/preview.rs", 1),
    ("crates/alpheus-center/src/ui/displays.rs", 1),
    ("crates/alpheus-center/src/ui/hit.rs", 1),
    ("crates/alpheus-center/src/ui/home.rs", 1),
    ("crates/alpheus-common/src/backends/diagnostics.rs", 1),
    ("crates/alpheus-common/src/backends/mod.rs", 1),
    ("crates/alpheus-common/src/backends/network/wifi.rs", 1),
    ("crates/alpheus-common/src/backends/power.rs", 3),
    ("crates/alpheus-common/src/backends/sound.rs", 1),
    ("crates/alpheus-common/src/center_control.rs", 1),
    ("crates/alpheus-common/src/config.rs", 1),
    ("crates/alpheus-common/src/diagnostics/query.rs", 2),
    ("crates/alpheus-common/src/diagnostics/report.rs", 1),
    ("crates/alpheus-common/src/displays/geometry.rs", 2),
    ("crates/alpheus-common/src/displays/mod.rs", 3),
    ("crates/alpheus-common/src/displays/profiles.rs", 1),
    ("crates/alpheus-common/src/displays/wire.rs", 1),
    ("crates/alpheus-common/src/exec/fake.rs", 2),
    ("crates/alpheus-common/src/launcher_ipc.rs", 1),
    ("crates/alpheus-common/src/launcher_ipc/decode.rs", 1),
    ("crates/alpheus-common/src/launcher_ipc/verbs.rs", 11),
    ("crates/alpheus-common/src/radios/rfkill.rs", 1),
    ("crates/alpheus-common/src/settings/keys.rs", 2),
    ("crates/alpheus-common/src/theme/mod.rs", 1),
    ("crates/alpheus-common/src/theme/settings.rs", 4),
    ("crates/alpheus-common/src/wire/mod.rs", 1),
    ("crates/alpheus-daemon/src/appearance.rs", 1),
    ("crates/alpheus-daemon/src/compositor/hypr.rs", 2),
    ("crates/alpheus-daemon/src/compositor/mango.rs", 1),
    ("crates/alpheus-daemon/src/compositor/sway.rs", 1),
    ("crates/alpheus-daemon/src/config.rs", 1),
    ("crates/alpheus-daemon/src/config/bindings.rs", 1),
    ("crates/alpheus-daemon/src/config/captures.rs", 1),
    ("crates/alpheus-daemon/src/config/notify.rs", 1),
    ("crates/alpheus-daemon/src/config/resources.rs", 1),
    ("crates/alpheus-daemon/src/features/auto/gamma.rs", 2),
    ("crates/alpheus-daemon/src/features/auto/night.rs", 2),
    ("crates/alpheus-daemon/src/features/battery/charge.rs", 1),
    ("crates/alpheus-daemon/src/features/calendar/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/captures/mod.rs", 4),
    ("crates/alpheus-daemon/src/features/captures/pick.rs", 1),
    ("crates/alpheus-daemon/src/features/captures/pick_app.rs", 1),
    ("crates/alpheus-daemon/src/features/captures/screencopy.rs", 4),
    ("crates/alpheus-daemon/src/features/captures/select.rs", 1),
    ("crates/alpheus-daemon/src/features/captures/select_app.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/app.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/control.rs", 7),
    ("crates/alpheus-daemon/src/features/clipboard/device.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/history.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/offer.rs", 2),
    ("crates/alpheus-daemon/src/features/displays/app.rs", 3),
    ("crates/alpheus-daemon/src/features/displays/control.rs", 1),
    ("crates/alpheus-daemon/src/features/displays/wlr.rs", 2),
    ("crates/alpheus-daemon/src/features/hooks/app.rs", 1),
    ("crates/alpheus-daemon/src/features/hooks/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/calc.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/config.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/matching.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/matching/ranker.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/model.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/processes_app.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/socket.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/surface.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/app.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/tools/binds/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/catalog.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/tools/config.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/diag.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/nav/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/panel.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/view/sheet.rs", 3),
    ("crates/alpheus-daemon/src/features/media/mod.rs", 3),
    ("crates/alpheus-daemon/src/features/notes/app.rs", 1),
    ("crates/alpheus-daemon/src/features/notes/model.rs", 1),
    ("crates/alpheus-daemon/src/features/notes/tabs.rs", 1),
    ("crates/alpheus-daemon/src/features/notify/bubbles_surface.rs", 2),
    ("crates/alpheus-daemon/src/features/notify/mod.rs", 6),
    ("crates/alpheus-daemon/src/features/osd/mod.rs", 5),
    ("crates/alpheus-daemon/src/features/osd/surface.rs", 1),
    ("crates/alpheus-daemon/src/features/portal/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/power/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/privacy/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/rows.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/shield.rs", 1),
    ("crates/alpheus-daemon/src/features/quick/types.rs", 3),
    ("crates/alpheus-daemon/src/features/quick/vpn.rs", 1),
    ("crates/alpheus-daemon/src/features/shield/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/timer/mod.rs", 4),
    ("crates/alpheus-daemon/src/features/voice/app/dictate.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/app/read.rs", 2),
    ("crates/alpheus-daemon/src/features/voice/config.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/dictation.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/reader.rs", 1),
    ("crates/alpheus-daemon/src/features/wallpaper/surface.rs", 1),
    ("crates/alpheus-daemon/src/grid.rs", 3),
    ("crates/alpheus-daemon/src/keys.rs", 1),
    ("crates/alpheus-daemon/src/link.rs", 2),
    ("crates/alpheus-daemon/src/list.rs", 1),
    ("crates/alpheus-daemon/src/modules.rs", 1),
    ("crates/alpheus-daemon/src/pipewire/wire.rs", 1),
    ("crates/alpheus-daemon/src/popup.rs", 5),
    ("crates/alpheus-daemon/src/session_bus/bus.rs", 3),
    ("crates/alpheus-daemon/src/session_bus/codec/menu.rs", 2),
    ("crates/alpheus-daemon/src/session_bus/host.rs", 1),
    ("crates/alpheus-daemon/src/session_bus/hover.rs", 2),
    ("crates/alpheus-daemon/src/session_bus/mod.rs", 3),
    ("crates/alpheus-daemon/src/session_bus/router.rs", 1),
    ("crates/alpheus-daemon/src/sources/dbus/bt.rs", 1),
    ("crates/alpheus-daemon/src/sources/dbus/bt_act.rs", 2),
    ("crates/alpheus-daemon/src/sources/dbus/dbusrs_bus.rs", 1),
    ("crates/alpheus-daemon/src/sources/dbus/mod.rs", 1),
    ("crates/alpheus-daemon/src/sources/dbus/tap.rs", 2),
    ("crates/alpheus-daemon/src/sources/resources/gpu.rs", 1),
    ("crates/alpheus-daemon/src/sources/resources/mod.rs", 2),
    ("crates/alpheus-daemon/src/startup.rs", 1),
    ("crates/alpheus-daemon/src/state.rs", 1),
    ("crates/alpheus-daemon/src/system.rs", 5),
    ("crates/alpheus-daemon/src/watch.rs", 2),
    ("crates/alpheus-daemon/src/wayland.rs", 2),
    ("crates/alpheus-keyring-prompt/src/app.rs", 2),
    ("crates/alpheus-keyring-prompt/src/exchange.rs", 1),
    ("crates/alpheus-keyring-prompt/src/prompter.rs", 2),
    ("crates/alpheus-lock/src/auth.rs", 1),
    ("crates/alpheus-lock/src/session.rs", 2),
    ("crates/alpheus-paint/src/masks.rs", 1),
    ("crates/alpheus-pinentry/src/app.rs", 1),
    ("crates/alpheus-polkit/src/agent.rs", 1),
];

/// The important types of a file's production code, by name.
pub fn important_types(text: &str) -> Vec<String> {
    let view = blanked(&production_code(text));
    let b = view.as_bytes();
    let depth = depth_per_line(&view);
    let mut declared = Vec::new();
    let mut impls = Vec::new();
    let mut offset = 0;
    for (n, line) in view.split_inclusive('\n').enumerate() {
        let start = offset;
        offset += line.len();
        if depth[n] != 0 || line.starts_with(char::is_whitespace) {
            continue;
        }
        let rest = without_visibility(line.trim_end());
        if let Some(name) = rest.strip_prefix("struct ").or_else(|| rest.strip_prefix("enum ")) {
            let name: String = name.chars().take_while(|c| is_ident(*c as u8)).collect();
            declared.push((name, lines_of_declaration(b, start)));
        } else if let Some(rest) = rest.strip_prefix("impl") {
            if let Some(name) = inherent_target(rest) {
                impls.push(name);
            }
        }
    }
    declared.into_iter().filter(|(name, lines)| *lines >= LONG_TYPE || impls.contains(name)).map(|(name, _)| name).collect()
}

fn without_visibility(line: &str) -> &str {
    let Some(r) = line.strip_prefix("pub") else { return line };
    r.strip_prefix('(').map_or(r, |p| p.split_once(')').map_or(p, |(_, t)| t)).trim_start()
}

/// The first type an `impl` names: `impl Name {`, `impl<T> Name<T> {`. A trait impl names its
/// trait first (`impl Default for B`), which is no declared type, so it counts for nothing.
fn inherent_target(after_impl: &str) -> Option<String> {
    let header = after_impl.split('{').next()?;
    let mut rest = header.trim_start();
    if rest.starts_with('<') {
        let mut depth = 0;
        let end = rest.find(|c| {
            depth += i32::from(c == '<') - i32::from(c == '>');
            depth == 0
        })?;
        rest = rest[end + 1..].trim_start();
    }
    let name: String = rest.chars().take_while(|c| is_ident(*c as u8)).collect();
    (!name.is_empty()).then_some(name)
}

/// The brace depth at the start of each line.
fn depth_per_line(view: &str) -> Vec<usize> {
    let mut depth = 0usize;
    view.lines()
        .map(|line| {
            let here = depth;
            depth = (depth + line.matches('{').count()).saturating_sub(line.matches('}').count());
            here
        })
        .collect()
}

/// The lines from a declaration's first line to its closing brace or its `;`.
fn lines_of_declaration(b: &[u8], start: usize) -> usize {
    let end = b[start..].iter().position(|c| matches!(c, b'{' | b';')).map_or(b.len(), |i| start + i);
    let end = if b.get(end) == Some(&b'{') { close_of(b, end) } else { end };
    1 + b[start..end.min(b.len())].iter().filter(|c| **c == b'\n').count()
}

fn measured() -> Found {
    production_files(None)
        .into_iter()
        .map(|(rel, text)| (rel, important_types(&text).len().saturating_sub(1)))
        .filter(|(_, n)| *n > CEILING)
        .collect()
}

#[test]
fn a_file_declares_one_important_type() {
    let (over, _) = compare(&measured(), CROWDED, CEILING, SLACK, "give each important type a file named after it");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_crowded_file_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(), CROWDED, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_type_with_an_inherent_impl_or_a_long_body_is_important() {
    let text = "pub struct A;\nimpl A {\n    fn f(&self) {}\n}\nstruct B;\nimpl Default for B {\n}\nenum C {\n    X,\n}\npub(crate) struct D<T> {\n    t: T,\n}\nimpl<T> D<T> {\n}\n";
    assert_eq!(important_types(text), ["A", "D"]);
}

#[test]
fn a_long_data_type_is_important_alone() {
    let fields: String = (0..16).map(|i| format!("    f{i}: u8,\n")).collect();
    assert_eq!(important_types(&format!("struct Big {{\n{fields}}}\nstruct Small {{\n    a: u8,\n}}\n")), ["Big"]);
}

#[test]
fn a_type_in_a_function_a_comment_or_a_test_module_is_not_read() {
    let text =
        "fn f() {\n    struct L;\n    impl L {}\n}\n// struct M;\nstruct N;\n#[cfg(test)]\nmod tests {\n    struct T;\n    impl T {}\n}\n";
    assert!(important_types(text).is_empty());
}
