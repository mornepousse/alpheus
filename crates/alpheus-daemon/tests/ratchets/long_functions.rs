//! The functions over 60 lines, each with its length: a function not listed here is at most 60
//! lines, and a listed one only shrinks. See docs/STYLE.md, rule 2.

/// A function over this is listed or fails.
pub const CEILING: usize = 60;
/// How far a listed length may sit above the function's real length before the entry must be
/// lowered.
pub const SLACK: usize = 10;

/// Production functions over the ceiling (workspace path, function name, lines).
pub const LONG: &[(&str, &str, usize)] = &[
    ("crates/alpheus-card/src/shell.rs", "connect", 68),
    ("crates/alpheus-daemon/src/background.rs", "opaque_rects", 76),
    ("crates/alpheus-daemon/src/captures/pick_app.rs", "pick_paint", 94),
    ("crates/alpheus-daemon/src/captures/select_app.rs", "select_draw", 61),
    ("crates/alpheus-daemon/src/compositor/hypr.rs", "apply", 66),
    ("crates/alpheus-daemon/src/compositor/mango.rs", "state", 81),
    ("crates/alpheus-daemon/src/compositor/niri.rs", "apply_line", 110),
    ("crates/alpheus-daemon/src/config.rs", "from_text", 187),
    ("crates/alpheus-daemon/src/hooks/mod.rs", "env", 66),
    ("crates/alpheus-daemon/src/hooks/mod.rs", "on_msg", 84),
    ("crates/alpheus-daemon/src/features/launcher/calc.rs", "lex_number", 64),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs", "parse", 70),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs", "exec_argv", 77),
    ("crates/alpheus-daemon/src/features/launcher/host.rs", "request_now", 90),
    ("crates/alpheus-daemon/src/features/launcher/host.rs", "launcher_open_apps", 62),
    ("crates/alpheus-daemon/src/features/launcher/matching/ranker.rs", "matching", 73),
    ("crates/alpheus-daemon/src/features/launcher/model/rank.rs", "rank_results", 84),
    ("crates/alpheus-daemon/src/features/launcher/model/tools.rs", "apply_tools", 71),
    ("crates/alpheus-daemon/src/features/launcher/socket_glue.rs", "watch_connection", 111),
    ("crates/alpheus-daemon/src/features/launcher/surface.rs", "launcher_open", 122),
    ("crates/alpheus-daemon/src/features/launcher/surface.rs", "launcher_outcome_inner", 106),
    ("crates/alpheus-daemon/src/features/launcher/tools/binds/sway.rs", "parse", 91),
    ("crates/alpheus-daemon/src/features/launcher/tools/catalog.rs", "build", 99),
    ("crates/alpheus-daemon/src/features/launcher/tools/config.rs", "validate", 91),
    ("crates/alpheus-daemon/src/features/launcher/tools/read.rs", "run_job", 62),
    ("crates/alpheus-daemon/src/features/launcher/view/binds.rs", "render", 78),
    ("crates/alpheus-daemon/src/features/launcher/view/panel.rs", "render_sheet", 90),
    ("crates/alpheus-daemon/src/features/launcher/view/panel.rs", "draw_card", 84),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/launcher.rs", "item", 85),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/launcher.rs", "card", 106),
    ("crates/alpheus-daemon/src/layout.rs", "lay_out_capped", 66),
    ("crates/alpheus-daemon/src/features/notes/surface.rs", "notes_open", 84),
    ("crates/alpheus-daemon/src/features/notes/view.rs", "render", 76),
    ("crates/alpheus-daemon/src/notify/mod.rs", "take_in", 109),
    ("crates/alpheus-daemon/src/osd/mod.rs", "side", 74),
    ("crates/alpheus-daemon/src/painter.rs", "paint_bar", 95),
    ("crates/alpheus-daemon/src/painter.rs", "paint_boxed", 68),
    ("crates/alpheus-daemon/src/painter/shapes.rs", "paint_shapes", 71),
    ("crates/alpheus-daemon/src/popup.rs", "popup_open", 107),
    ("crates/alpheus-daemon/src/popup.rs", "popup_close", 62),
    ("crates/alpheus-daemon/src/quick/app.rs", "quick_toggle", 74),
    ("crates/alpheus-daemon/src/quick/app.rs", "quick_tick", 66),
    ("crates/alpheus-daemon/src/quick/app.rs", "quick_take", 73),
    ("crates/alpheus-daemon/src/quick/keys.rs", "key", 65),
    ("crates/alpheus-daemon/src/quick/keys.rs", "press", 119),
    ("crates/alpheus-daemon/src/quick/mod.rs", "due", 71),
    ("crates/alpheus-daemon/src/quick/mod.rs", "fit", 77),
    ("crates/alpheus-daemon/src/resources/mod.rs", "figure", 66),
    ("crates/alpheus-daemon/src/resources/mod.rs", "render", 66),
    ("crates/alpheus-daemon/src/session_bus/codec/signal.rs", "signal", 76),
    ("crates/alpheus-daemon/src/session_bus/menu.rs", "render", 75),
    ("crates/alpheus-daemon/src/session_bus/router.rs", "answer", 67),
    ("crates/alpheus-daemon/src/session_bus/router.rs", "signal", 61),
    ("crates/alpheus-daemon/src/session_bus/watcher.rs", "handle", 72),
    ("crates/alpheus-daemon/src/sources/dbus/mod.rs", "start", 76),
    ("crates/alpheus-daemon/src/sources/dbus/run.rs", "run_supervised", 79),
    ("crates/alpheus-daemon/src/sources/dbus/session.rs", "session", 249),
    ("crates/alpheus-daemon/src/sources/mod.rs", "supervise", 67),
    ("crates/alpheus-daemon/src/startup.rs", "build_app", 66),
    ("crates/alpheus-daemon/src/timer/app.rs", "shutdown_check_clock", 80),
    ("crates/alpheus-daemon/src/tray/bridge.rs", "tray_output", 110),
    ("crates/alpheus-daemon/src/tray/menu_app.rs", "menu_layout_changed", 67),
    ("crates/alpheus-daemon/src/wayland.rs", "new", 118),
    ("crates/alpheus-daemon/src/wayland.rs", "closed", 66),
    ("crates/alpheus-daemon/src/wayland.rs", "pointer_frame", 147),
    ("crates/alpheus-lock/src/session/paint.rs", "paint_content", 72),
    ("crates/alpheus-paint/src/fonts.rs", "from_dir", 62),
    ("crates/alpheus-polkit/src/run.rs", "run", 66),
];

/// Functions over the ceiling whose body is one `match` or one array whose arms are data (workspace
/// path, function name, lines, why).
pub const TABLES: &[(&str, &str, usize, &str)] = &[];
