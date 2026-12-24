//! The listed offenders of `inline_tests.rs`: workspace path (or `path::name`) and the figure it only lowers
//! from. Data only; the counting is in the sibling file.

/// Production files whose inline test modules hold more than the ceiling (workspace path, lines).
pub const OVER: &[(&str, usize)] = &[
    ("crates/alpheus-base/src/log.rs", 88),
    ("crates/alpheus-center/src/app/run/mod.rs", 408),
    ("crates/alpheus-common/src/backends/settings/mod.rs", 87),
    ("crates/alpheus-common/src/exec/fake.rs", 193),
    ("crates/alpheus-common/src/scope.rs", 120),
    ("crates/alpheus-common/src/theme/mod.rs", 209),
    ("crates/alpheus-sources/src/backlight.rs", 129),
    ("crates/alpheus-sources-dbus/src/battery/upower.rs", 213),
    ("crates/alpheus-daemon/src/features/clipboard/app.rs", 184),
    ("crates/alpheus-daemon/src/features/clipboard/control.rs", 109),
    ("crates/alpheus-daemon/src/features/notes/app.rs", 198),
    ("crates/alpheus-daemon/src/features/power/app.rs", 195),
    ("crates/alpheus-daemon/src/features/quick/bt_app.rs", 143),
    ("crates/alpheus-daemon/src/features/tray/hover/mod.rs", 226),
    ("crates/alpheus-sources-dbus/src/bluetooth/bt.rs", 264),
    ("crates/alpheus-sources-dbus/src/nm/network.rs", 114),
    ("crates/alpheus-sources-dbus/src/wire/props.rs", 95),
    ("crates/alpheus-compositor/src/sessions/hypr.rs", 98),
    ("crates/alpheus-compositor/src/sessions/mango.rs", 97),
    ("crates/alpheus-compositor/src/sessions/sway.rs", 127),
    ("crates/alpheus-lock/src/auth/child/children.rs", 378),
    ("crates/alpheus-lock/src/password/field.rs", 263),
    ("crates/alpheus-lock/src/process/instance.rs", 154),
    ("crates/alpheus-lock/src/screen/layout.rs", 88),
    ("crates/alpheus-lock/src/auth/pam.rs", 147),
    ("crates/alpheus-lock/src/screen/painter.rs", 208),
    ("crates/alpheus-lock/src/auth/wire.rs", 84),
    ("crates/alpheus-paint/src/pixels.rs", 123),
];
