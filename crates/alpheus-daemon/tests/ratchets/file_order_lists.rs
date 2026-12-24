//! The listed offenders of `file_order.rs`: workspace path (or `path::name`) and the figure it only lowers
//! from. Data only; the counting is in the sibling file.

/// Production files whose items are out of order (workspace path, breaks).
pub const OUT_OF_ORDER: &[(&str, usize)] = &[
    ("crates/alpheus-center/src/app/center/tabs/appearance/mod.rs", 1),
    ("crates/alpheus-center/src/app/center/tabs/displays/mod.rs", 2),
    ("crates/alpheus-center/src/app/center/run/foreground.rs", 1),
    ("crates/alpheus-center/src/app/center/tabs/journal/mod.rs", 2),
    ("crates/alpheus-center/src/app/center/run/mod.rs", 2),
    ("crates/alpheus-center/src/app/center/tabs/settings/rules.rs", 3),
    ("crates/alpheus-common/src/exec/mod.rs", 1),
    ("crates/alpheus-common/src/launcher_ipc/verbs.rs", 2),
    ("crates/alpheus-common/src/scope.rs", 1),
    ("crates/alpheus-common/src/theme/mod.rs", 5),
    ("crates/alpheus-common/src/theme/presets/mod.rs", 17),
    ("crates/alpheus-common/src/theme/settings/mod.rs", 6),
    ("crates/alpheus-keyring-prompt/src/exchange/mod.rs", 1),
    ("crates/alpheus-launch/src/lib.rs", 4),
    ("crates/alpheus-lock/src/layout.rs", 1),
    ("crates/alpheus-lock/src/pam.rs", 8),
];
