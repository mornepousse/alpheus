//! The functions over 60 lines, each with its length: a function not listed here is at most 60
//! lines, and a listed one only shrinks. See docs/STYLE.md, rule 2.

/// A function over this is listed or fails.
pub const CEILING: usize = 60;
/// How far a listed length may sit above the function's real length before the entry must be
/// lowered.
pub const SLACK: usize = 10;

/// Production functions over the ceiling (workspace path, function name, lines).
pub const LONG: &[(&str, &str, usize)] = &[
    ("crates/alpheus-daemon/src/features/captures/pick_app/mod.rs", "pick_paint", 68),
    ("crates/alpheus-daemon/src/features/captures/select_app/mod.rs", "select_draw", 61),
    ("crates/alpheus-daemon/src/compositor/hypr.rs", "apply", 66),
    ("crates/alpheus-daemon/src/compositor/mango.rs", "state", 81),
    ("crates/alpheus-daemon/src/features/hooks/mod.rs", "env", 66),
    ("crates/alpheus-daemon/src/features/launcher/calc/mod.rs", "lex_number", 64),
    ("crates/alpheus-daemon/src/features/launcher/desktop/mod.rs", "parse", 70),
    ("crates/alpheus-daemon/src/features/launcher/desktop/mod.rs", "exec_argv", 77),
    ("crates/alpheus-daemon/src/features/launcher/host/mod.rs", "request_now", 90),
    ("crates/alpheus-daemon/src/features/launcher/matching/ranker.rs", "matching", 73),
    ("crates/alpheus-daemon/src/features/launcher/model/rank/mod.rs", "rank_results", 84),
    ("crates/alpheus-daemon/src/features/launcher/model/tools/mod.rs", "apply_tools", 71),
    ("crates/alpheus-daemon/src/features/launcher/tools/binds/sway.rs", "parse", 91),
    ("crates/alpheus-daemon/src/features/launcher/tools/config/mod.rs", "validate", 91),
    ("crates/alpheus-daemon/src/features/launcher/tools/read/mod.rs", "run_job", 62),
    ("crates/alpheus-daemon/src/features/launcher/view/binds.rs", "render", 78),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/mod.rs", "render_sheet", 90),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/mod.rs", "draw_card", 84),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/launcher/mod.rs", "item", 85),
    ("crates/alpheus-daemon/src/layout/mod.rs", "lay_out_capped", 66),
    ("crates/alpheus-daemon/src/features/notes/surface.rs", "notes_open", 64),
    ("crates/alpheus-daemon/src/features/notify/mod.rs", "take_in", 78),
    ("crates/alpheus-surface/src/paint/grid_paint.rs", "paint_boxed", 68),
    ("crates/alpheus-surface/src/paint/shapes.rs", "paint_shapes", 71),
    ("crates/alpheus-daemon/src/popup/mod.rs", "popup_close", 62),
    ("crates/alpheus-daemon/src/features/quick/app/mod.rs", "quick_tick", 66),
    ("crates/alpheus-daemon/src/features/quick/keys.rs", "key", 65),
    ("crates/alpheus-daemon/src/features/quick/mod.rs", "due", 71),
    ("crates/alpheus-daemon/src/features/resources/mod.rs", "figure", 66),
    ("crates/alpheus-daemon/src/features/resources/mod.rs", "render", 66),
    ("crates/alpheus-daemon/src/session_bus/codec/signal.rs", "signal", 76),
    ("crates/alpheus-daemon/src/session_bus/menu/mod.rs", "render", 75),
    ("crates/alpheus-daemon/src/session_bus/router.rs", "answer", 67),
    ("crates/alpheus-daemon/src/session_bus/router.rs", "signal", 61),
    ("crates/alpheus-daemon/src/session_bus/watcher.rs", "handle", 72),
    ("crates/alpheus-daemon/src/sources/dbus/mod.rs", "start", 76),
    ("crates/alpheus-daemon/src/sources/dbus/run.rs", "run_supervised", 79),
    ("crates/alpheus-daemon/src/sources/mod.rs", "supervise", 67),
    ("crates/alpheus-daemon/src/features/tray/menu_app/mod.rs", "menu_layout_changed", 67),
    ("crates/alpheus-daemon/src/wayland/mod.rs", "new", 95),
    ("crates/alpheus-daemon/src/wayland/layer.rs", "closed", 66),
];

/// Functions over the ceiling whose body is one `match` or one array whose arms are data (workspace
/// path, function name, lines, why).
pub const TABLES: &[(&str, &str, usize, &str)] = &[];
