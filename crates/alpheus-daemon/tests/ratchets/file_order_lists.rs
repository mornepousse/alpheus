//! The listed offenders of `file_order.rs`: workspace path (or `path::name`) and the figure it only lowers
//! from. Data only; the counting is in the sibling file.

/// Production files whose items are out of order (workspace path, breaks).
pub const OUT_OF_ORDER: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app/appearance/mod.rs", 1),
    ("crates/alpheus-center/src/app/displays/mod.rs", 2),
    ("crates/alpheus-center/src/app/foreground.rs", 1),
    ("crates/alpheus-center/src/app/journal/mod.rs", 2),
    ("crates/alpheus-center/src/app/run/mod.rs", 2),
    ("crates/alpheus-center/src/app/settings/rules.rs", 3),
    ("crates/alpheus-common/src/backends/network/mod.rs", 1),
    ("crates/alpheus-common/src/compositor.rs", 1),
    ("crates/alpheus-common/src/config/terminals.rs", 2),
    ("crates/alpheus-common/src/diagnostics/query.rs", 2),
    ("crates/alpheus-common/src/diagnostics/report/redact.rs", 1),
    ("crates/alpheus-common/src/exec/mod.rs", 1),
    ("crates/alpheus-common/src/launcher_ipc/verbs.rs", 2),
    ("crates/alpheus-common/src/quick_argv.rs", 1),
    ("crates/alpheus-common/src/scope.rs", 1),
    ("crates/alpheus-common/src/settings/keys/mod.rs", 6),
    ("crates/alpheus-common/src/theme/mod.rs", 5),
    ("crates/alpheus-common/src/theme/presets/mod.rs", 17),
    ("crates/alpheus-common/src/theme/settings/mod.rs", 6),
    ("crates/alpheus-common/src/toggle_state.rs", 1),
    ("crates/alpheus-common/src/local_time/clock/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/captures/app.rs", 1),
    ("crates/alpheus-daemon/src/startup/mod.rs", 1),
    ("crates/alpheus-daemon/src/wayland/clicks.rs", 1),
    ("crates/alpheus-keyring-prompt/src/exchange/mod.rs", 1),
    ("crates/alpheus-launch/src/lib.rs", 4),
    ("crates/alpheus-lock/src/layout.rs", 1),
    ("crates/alpheus-lock/src/pam.rs", 8),
];
