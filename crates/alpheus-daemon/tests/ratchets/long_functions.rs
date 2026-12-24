//! The functions over 60 lines, each with its length: a function not listed here is at most 60
//! lines, and a listed one only shrinks. See docs/STYLE.md, rule 2.

/// A function over this is listed or fails.
pub const CEILING: usize = 60;
/// How far a listed length may sit above the function's real length before the entry must be
/// lowered.
pub const SLACK: usize = 10;

/// Production functions over the ceiling (workspace path, function name, lines).
pub const LONG: &[(&str, &str, usize)] = &[
    ("crates/alpheus-daemon/src/features/captures/pick_app/mod.rs", "paint", 66),
    ("crates/alpheus-compositor/src/models/hypr/model.rs", "apply", 66),
    ("crates/alpheus-compositor/src/models/mango/mod.rs", "state", 81),
    ("crates/alpheus-daemon/src/features/hooks/event.rs", "env", 66),
    ("crates/alpheus-launcher-kit/src/calc/evaluate.rs", "lex_number", 64),
    ("crates/alpheus-launcher-kit/src/desktop/parse.rs", "parse", 70),
    ("crates/alpheus-launcher-kit/src/desktop/exec_context.rs", "exec_argv", 77),
    ("crates/alpheus-daemon/src/features/launcher/host/mod.rs", "request_now", 90),
    ("crates/alpheus-launcher/src/matching/ranker/mod.rs", "matching", 73),
    ("crates/alpheus-launcher/src/state/launcher/rank.rs", "rank_results", 84),
    ("crates/alpheus-launcher/src/state/launcher/tools.rs", "apply_tools", 71),
    ("crates/alpheus-launcher/src/tools/binds/sway.rs", "parse", 91),
    ("crates/alpheus-config/src/tools/validate.rs", "validate", 91),
    ("crates/alpheus-launcher/src/tools/read/job_event.rs", "run_job", 62),
    ("crates/alpheus-launcher/src/view/binds.rs", "render", 78),
    ("crates/alpheus-launcher/src/view/panel/mod.rs", "render_sheet", 90),
    ("crates/alpheus-launcher/src/view/panel/mod.rs", "draw_card", 84),
    ("crates/alpheus-launcher/src/view/panel/launcher.rs", "item", 85),
    ("crates/alpheus-bar/src/layout/bar.rs", "lay_out_capped", 66),
    ("crates/alpheus-notify/src/notify/center/intake.rs", "take_in", 78),
    ("crates/alpheus-surface/src/paint/grid_paint.rs", "paint_boxed", 68),
    ("crates/alpheus-surface/src/paint/shapes.rs", "paint_shapes", 71),
    ("crates/alpheus-daemon/src/features/quick/app/act.rs", "quick_tick", 66),
    ("crates/alpheus-quick/src/panel/quick/keys.rs", "key", 65),
    ("crates/alpheus-quick/src/panel/quick/due.rs", "due", 71),
    ("crates/alpheus-popups/src/resources/figure.rs", "figure", 66),
    ("crates/alpheus-popups/src/resources/popup.rs", "render", 66),
    ("crates/alpheus-session-bus/src/codec/signal.rs", "signal", 76),
    ("crates/alpheus-daemon/src/features/tray/menu/render.rs", "render", 75),
    ("crates/alpheus-session-bus/src/tray/watcher.rs", "handle", 72),
    ("crates/alpheus-sources-dbus/src/session/start.rs", "start", 76),
    ("crates/alpheus-sources-dbus/src/session/run.rs", "run_supervised", 79),
    ("crates/alpheus-sources/src/supervise/source.rs", "supervise", 67),
    ("crates/alpheus-daemon/src/wayland/app/build.rs", "new", 82),
    ("crates/alpheus-daemon/src/wayland/app/surface/layer.rs", "closed", 65),
];

/// Functions over the ceiling whose body is one `match` or one array whose arms are data (workspace
/// path, function name, lines, why).
pub const TABLES: &[(&str, &str, usize, &str)] = &[];
