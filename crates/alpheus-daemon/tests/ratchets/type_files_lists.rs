//! The listed offenders of `type_files.rs`: workspace path (or `path::name`) and the figure it only lowers
//! from. Data only; the counting is in the sibling file.

/// Files with more than one important type (workspace path, types beyond the first).
pub const CROWDED: &[(&str, usize)] = &[
    ("crates/alpheus-common/src/launcher_ipc/decode.rs", 1),
    ("crates/alpheus-compositor/src/models/mango/mod.rs", 1),
    ("crates/alpheus-compositor/src/models/sway/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/auto/gamma/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/captures/screencopy/frame_data.rs", 1),
    ("crates/alpheus-captures/src/select/selection.rs", 1),
    ("crates/alpheus-daemon/src/features/clipboard/control.rs", 4),
    ("crates/alpheus-launcher-kit/src/clipboard/history/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/displays/app.rs", 1),
    ("crates/alpheus-displays/src/control/controller/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/displays/wlr.rs", 2),
    ("crates/alpheus-daemon/src/features/hooks/app.rs", 1),
    ("crates/alpheus-config/src/launcher/launcher_config.rs", 1),
    ("crates/alpheus-launcher/src/matching/ranker/mod.rs", 1),
    ("crates/alpheus-launcher/src/state/launcher/mod.rs", 1),
    ("crates/alpheus-launcher/src/tools/catalog/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/notify/bubbles_surface.rs", 1),
    ("crates/alpheus-notify/src/notify/center/mod.rs", 3),
    ("crates/alpheus-quick/src/panel/quick/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/wallpaper/surface.rs", 1),
    ("crates/alpheus-daemon/src/shell/popup/mod.rs", 1),
    ("crates/alpheus-daemon/src/features/tray/hover/mod.rs", 2),
    ("crates/alpheus-sources-dbus/src/bluetooth/bt.rs", 1),
    ("crates/alpheus-sources/src/resources/reader/mod.rs", 2),
    ("crates/alpheus-daemon/src/watch/watches/mod.rs", 1),
    ("crates/alpheus-keyring-prompt/src/prompt/prompter.rs", 1),
    ("crates/alpheus-keyring-prompt/src/wire/exchange/mod.rs", 1),
    ("crates/alpheus-lock/src/session/app/mod.rs", 1),
];
