//! Items more visible than they need to be. A struct field is private unless something outside
//! the type reads it: the ratchet counts the bare `pub` fields of each file's structs. In the
//! daemon's feature folders, outside a feature's `mod.rs` (its public face), a bare `pub` item
//! (fn, struct, enum, const, static, type, trait) is `pub(super)` or `pub(crate)` at most: the
//! ratchet counts them. Each file is listed with its count and only shrinks. A `pub(crate)`
//! field or item is not counted: it is already narrowed. See docs/STYLE.md, rule 4.

use super::functions::{close_of, is_ident};
use super::listed::{Found, compare};
use super::{blanked, production_code_without_comments, production_files};

/// A file has no such field or item (none allowed).
const CEILING: usize = 0;
/// A listed figure is exact.
const SLACK: usize = 0;
/// Where the feature rule applies.
const FEATURES: &str = "crates/alpheus-daemon/src/features/";

/// Files with bare `pub` struct fields (workspace path, count).
const PUB_FIELDS: &[(&str, usize)] = &[
    ("crates/alpheus-card/src/card.rs", 11),
    ("crates/alpheus-card/src/field.rs", 2),
    ("crates/alpheus-card/src/shell.rs", 2),
    ("crates/alpheus-center/src/app/appearance.rs", 16),
    ("crates/alpheus-center/src/app/diagnostics.rs", 27),
    ("crates/alpheus-center/src/app/displays.rs", 19),
    ("crates/alpheus-center/src/app/displays/panel.rs", 13),
    ("crates/alpheus-center/src/app/foreground.rs", 3),
    ("crates/alpheus-center/src/app/item.rs", 21),
    ("crates/alpheus-center/src/app/journal.rs", 20),
    ("crates/alpheus-center/src/app/keymap.rs", 2),
    ("crates/alpheus-center/src/app/mod.rs", 30),
    ("crates/alpheus-center/src/app/report_views.rs", 8),
    ("crates/alpheus-center/src/app/run.rs", 5),
    ("crates/alpheus-center/src/app/settings.rs", 8),
    ("crates/alpheus-center/src/app/settings/edit.rs", 8),
    ("crates/alpheus-center/src/app/settings/lists.rs", 3),
    ("crates/alpheus-center/src/app/settings/picker.rs", 2),
    ("crates/alpheus-center/src/app/settings/rows.rs", 5),
    ("crates/alpheus-center/src/app/settings/rules.rs", 3),
    ("crates/alpheus-center/src/app/tab.rs", 8),
    ("crates/alpheus-center/src/app/voice.rs", 1),
    ("crates/alpheus-center/src/theme.rs", 22),
    ("crates/alpheus-center/src/theme_file.rs", 3),
    ("crates/alpheus-center/src/ui/home.rs", 5),
    ("crates/alpheus-center/src/ui/shape.rs", 4),
    ("crates/alpheus-common/src/backends/airplane.rs", 2),
    ("crates/alpheus-common/src/backends/battery.rs", 2),
    ("crates/alpheus-common/src/backends/bluetooth.rs", 4),
    ("crates/alpheus-common/src/backends/diagnostics.rs", 5),
    ("crates/alpheus-common/src/backends/energy.rs", 2),
    ("crates/alpheus-common/src/backends/mod.rs", 18),
    ("crates/alpheus-common/src/backends/network.rs", 8),
    ("crates/alpheus-common/src/backends/network/wifi.rs", 5),
    ("crates/alpheus-common/src/backends/night.rs", 2),
    ("crates/alpheus-common/src/backends/notifications.rs", 2),
    ("crates/alpheus-common/src/backends/portal.rs", 1),
    ("crates/alpheus-common/src/backends/power.rs", 14),
    ("crates/alpheus-common/src/backends/settings.rs", 6),
    ("crates/alpheus-common/src/backends/shield.rs", 3),
    ("crates/alpheus-common/src/backends/sound.rs", 8),
    ("crates/alpheus-common/src/backends/voice.rs", 3),
    ("crates/alpheus-common/src/center_control.rs", 2),
    ("crates/alpheus-common/src/config.rs", 17),
    ("crates/alpheus-common/src/config/font.rs", 3),
    ("crates/alpheus-common/src/config/terminals.rs", 5),
    ("crates/alpheus-common/src/diagnostics/analyze.rs", 2),
    ("crates/alpheus-common/src/diagnostics/crashes.rs", 5),
    ("crates/alpheus-common/src/diagnostics/journal.rs", 7),
    ("crates/alpheus-common/src/diagnostics/query.rs", 8),
    ("crates/alpheus-common/src/diagnostics/report.rs", 28),
    ("crates/alpheus-common/src/diagnostics/show.rs", 4),
    ("crates/alpheus-common/src/diagnostics/units.rs", 5),
    ("crates/alpheus-common/src/displays/geometry.rs", 10),
    ("crates/alpheus-common/src/displays/mod.rs", 17),
    ("crates/alpheus-common/src/displays/profiles.rs", 11),
    ("crates/alpheus-common/src/displays/wire.rs", 3),
    ("crates/alpheus-common/src/exec.rs", 8),
    ("crates/alpheus-common/src/launcher_ipc.rs", 3),
    ("crates/alpheus-common/src/launcher_ipc/verbs.rs", 2),
    ("crates/alpheus-common/src/polkit_request.rs", 6),
    ("crates/alpheus-common/src/power_menu.rs", 8),
    ("crates/alpheus-common/src/radios/kbd_backlight.rs", 3),
    ("crates/alpheus-common/src/radios/rfkill.rs", 3),
    ("crates/alpheus-common/src/retired.rs", 4),
    ("crates/alpheus-common/src/settings/keys.rs", 6),
    ("crates/alpheus-common/src/theme/mod.rs", 24),
    ("crates/alpheus-common/src/theme/presets.rs", 3),
    ("crates/alpheus-common/src/theme/settings.rs", 13),
    ("crates/alpheus-common/src/wire/battery.rs", 6),
    ("crates/alpheus-common/src/wire/mod.rs", 1),
    ("crates/alpheus-common/src/wire/settings.rs", 8),
    ("crates/alpheus-common/src/wire/shield.rs", 3),
    ("crates/alpheus-common/src/wire/voice.rs", 9),
    ("crates/alpheus-daemon/src/background.rs", 15),
    ("crates/alpheus-daemon/src/clock.rs", 7),
    ("crates/alpheus-daemon/src/compositor/hypr.rs", 4),
    ("crates/alpheus-daemon/src/compositor/mod.rs", 22),
    ("crates/alpheus-daemon/src/config.rs", 38),
    ("crates/alpheus-daemon/src/config/bindings.rs", 5),
    ("crates/alpheus-daemon/src/config/captures.rs", 12),
    ("crates/alpheus-daemon/src/config/notify.rs", 17),
    ("crates/alpheus-daemon/src/config/quick.rs", 18),
    ("crates/alpheus-daemon/src/config/resources.rs", 16),
    ("crates/alpheus-daemon/src/config/timer.rs", 26),
    ("crates/alpheus-daemon/src/features/auto/config.rs", 7),
    ("crates/alpheus-daemon/src/features/auto/night.rs", 5),
    ("crates/alpheus-daemon/src/features/auto/power.rs", 3),
    ("crates/alpheus-daemon/src/features/battery/alert.rs", 3),
    ("crates/alpheus-daemon/src/features/battery/bus.rs", 2),
    ("crates/alpheus-daemon/src/features/battery/charge.rs", 5),
    ("crates/alpheus-daemon/src/features/battery/config.rs", 4),
    ("crates/alpheus-daemon/src/features/battery/mod.rs", 16),
    ("crates/alpheus-daemon/src/features/battery/panel.rs", 1),
    ("crates/alpheus-daemon/src/features/calendar/mod.rs", 6),
    ("crates/alpheus-daemon/src/features/captures/deliver.rs", 6),
    ("crates/alpheus-daemon/src/features/captures/mod.rs", 12),
    ("crates/alpheus-daemon/src/features/captures/screencopy.rs", 6),
    ("crates/alpheus-daemon/src/features/captures/tools.rs", 3),
    ("crates/alpheus-daemon/src/features/center/mod.rs", 5),
    ("crates/alpheus-daemon/src/features/center/run.rs", 7),
    ("crates/alpheus-daemon/src/features/clipboard/device.rs", 4),
    ("crates/alpheus-daemon/src/features/clipboard/history.rs", 5),
    ("crates/alpheus-daemon/src/features/clipboard/offer.rs", 4),
    ("crates/alpheus-daemon/src/features/displays/model.rs", 19),
    ("crates/alpheus-daemon/src/features/hooks/mod.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/actions.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/calc.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/calc/units.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/config.rs", 18),
    ("crates/alpheus-daemon/src/features/launcher/config/files.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/config/prefixes.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/config/sources.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs", 23),
    ("crates/alpheus-daemon/src/features/launcher/files.rs", 10),
    ("crates/alpheus-daemon/src/features/launcher/files/preview.rs", 14),
    ("crates/alpheus-daemon/src/features/launcher/files/recent.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/files/show.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/files/xbel.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/history.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/matching.rs", 21),
    ("crates/alpheus-daemon/src/features/launcher/model.rs", 32),
    ("crates/alpheus-daemon/src/features/launcher/model/files.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/processes.rs", 15),
    ("crates/alpheus-daemon/src/features/launcher/run.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/scan.rs", 9),
    ("crates/alpheus-daemon/src/features/launcher/sources.rs", 6),
    ("crates/alpheus-daemon/src/features/launcher/surface.rs", 7),
    ("crates/alpheus-daemon/src/features/launcher/symbols.rs", 9),
    ("crates/alpheus-daemon/src/features/launcher/symbols/rank.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/tools/app.rs", 15),
    ("crates/alpheus-daemon/src/features/launcher/tools/binds/mod.rs", 17),
    ("crates/alpheus-daemon/src/features/launcher/tools/catalog.rs", 55),
    ("crates/alpheus-daemon/src/features/launcher/tools/config.rs", 29),
    ("crates/alpheus-daemon/src/features/launcher/tools/nav/mod.rs", 12),
    ("crates/alpheus-daemon/src/features/launcher/tools/panel.rs", 11),
    ("crates/alpheus-daemon/src/features/launcher/view.rs", 6),
    ("crates/alpheus-daemon/src/features/launcher/view/sheet.rs", 46),
    ("crates/alpheus-daemon/src/features/media/mod.rs", 25),
    ("crates/alpheus-daemon/src/features/media/popup.rs", 3),
    ("crates/alpheus-daemon/src/features/notify/bubbles.rs", 4),
    ("crates/alpheus-daemon/src/features/notify/dnd.rs", 3),
    ("crates/alpheus-daemon/src/features/notify/mod.rs", 35),
    ("crates/alpheus-daemon/src/features/notify/panel.rs", 6),
    ("crates/alpheus-daemon/src/features/osd/mod.rs", 7),
    ("crates/alpheus-daemon/src/features/portal/config.rs", 1),
    ("crates/alpheus-daemon/src/features/portal/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/power/mod.rs", 12),
    ("crates/alpheus-daemon/src/features/privacy/camera.rs", 2),
    ("crates/alpheus-daemon/src/features/privacy/mod.rs", 16),
    ("crates/alpheus-daemon/src/features/quick/bt.rs", 12),
    ("crates/alpheus-daemon/src/features/quick/dnd.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/keys.rs", 3),
    ("crates/alpheus-daemon/src/features/quick/mod.rs", 34),
    ("crates/alpheus-daemon/src/features/quick/shield.rs", 8),
    ("crates/alpheus-daemon/src/features/quick/types.rs", 28),
    ("crates/alpheus-daemon/src/features/quick/vpn.rs", 15),
    ("crates/alpheus-daemon/src/features/resources/mod.rs", 2),
    ("crates/alpheus-daemon/src/features/settings/apply/bar.rs", 4),
    ("crates/alpheus-daemon/src/features/settings/file.rs", 3),
    ("crates/alpheus-daemon/src/features/settings/mod.rs", 8),
    ("crates/alpheus-daemon/src/features/settings/overlay.rs", 2),
    ("crates/alpheus-daemon/src/features/shield/mod.rs", 9),
    ("crates/alpheus-daemon/src/features/shield/usb.rs", 5),
    ("crates/alpheus-daemon/src/features/timer/mod.rs", 7),
    ("crates/alpheus-daemon/src/features/timer/popup.rs", 2),
    ("crates/alpheus-daemon/src/features/timer/shutdown.rs", 2),
    ("crates/alpheus-daemon/src/features/timer/steps.rs", 9),
    ("crates/alpheus-daemon/src/features/voice/app.rs", 4),
    ("crates/alpheus-daemon/src/features/voice/app/dictate.rs", 10),
    ("crates/alpheus-daemon/src/features/voice/app/read.rs", 11),
    ("crates/alpheus-daemon/src/features/voice/config.rs", 12),
    ("crates/alpheus-daemon/src/features/voice/dictation.rs", 2),
    ("crates/alpheus-daemon/src/features/voice/mod.rs", 5),
    ("crates/alpheus-daemon/src/features/voice/reader.rs", 5),
    ("crates/alpheus-daemon/src/features/voice/settings.rs", 5),
    ("crates/alpheus-daemon/src/features/wallpaper/app.rs", 9),
    ("crates/alpheus-daemon/src/features/wallpaper/decode.rs", 3),
    ("crates/alpheus-daemon/src/features/wallpaper/job.rs", 4),
    ("crates/alpheus-daemon/src/features/wallpaper/mod.rs", 6),
    ("crates/alpheus-daemon/src/features/wallpaper/surface.rs", 5),
    ("crates/alpheus-daemon/src/features/wifi/attempt.rs", 11),
    ("crates/alpheus-daemon/src/features/wifi/mod.rs", 17),
    ("crates/alpheus-daemon/src/grid.rs", 12),
    ("crates/alpheus-daemon/src/inotify.rs", 3),
    ("crates/alpheus-daemon/src/keys.rs", 4),
    ("crates/alpheus-daemon/src/link.rs", 10),
    ("crates/alpheus-daemon/src/list.rs", 28),
    ("crates/alpheus-daemon/src/modules.rs", 10),
    ("crates/alpheus-daemon/src/painter/blocks.rs", 5),
    ("crates/alpheus-daemon/src/painter/split.rs", 4),
    ("crates/alpheus-daemon/src/pipewire/wire.rs", 52),
    ("crates/alpheus-daemon/src/placement.rs", 4),
    ("crates/alpheus-daemon/src/popup.rs", 17),
    ("crates/alpheus-daemon/src/session_bus/codec/menu.rs", 12),
    ("crates/alpheus-daemon/src/session_bus/host.rs", 14),
    ("crates/alpheus-daemon/src/session_bus/icons.rs", 3),
    ("crates/alpheus-daemon/src/session_bus/menu_session.rs", 2),
    ("crates/alpheus-daemon/src/session_bus/mod.rs", 2),
    ("crates/alpheus-daemon/src/session_bus/router.rs", 11),
    ("crates/alpheus-daemon/src/sources/dbus/mod.rs", 22),
    ("crates/alpheus-daemon/src/sources/dbus/units.rs", 2),
    ("crates/alpheus-daemon/src/sources/resources/gpu.rs", 2),
    ("crates/alpheus-daemon/src/sources/resources/mod.rs", 5),
    ("crates/alpheus-daemon/src/sources/resources/net.rs", 2),
    ("crates/alpheus-daemon/src/startup/wanted.rs", 7),
    ("crates/alpheus-daemon/src/state.rs", 21),
    ("crates/alpheus-daemon/src/sys.rs", 3),
    ("crates/alpheus-daemon/src/system.rs", 71),
    ("crates/alpheus-daemon/src/watch.rs", 4),
    ("crates/alpheus-daemon/src/wayland.rs", 3),
    ("crates/alpheus-keyring-prompt/src/app.rs", 5),
    ("crates/alpheus-keyring-prompt/src/prompter.rs", 2),
    ("crates/alpheus-keyring-prompt/src/props.rs", 7),
    ("crates/alpheus-lock/src/date.rs", 2),
    ("crates/alpheus-lock/src/layout.rs", 9),
    ("crates/alpheus-lock/src/screen.rs", 5),
    ("crates/alpheus-paint/src/fonts.rs", 16),
    ("crates/alpheus-paint/src/frame.rs", 8),
    ("crates/alpheus-paint/src/masks.rs", 2),
    ("crates/alpheus-paint/src/overlay.rs", 5),
    ("crates/alpheus-pinentry/src/session.rs", 11),
    ("crates/alpheus-wifi-qr/src/payload.rs", 4),
    ("crates/alpheus/src/mode.rs", 2),
];
/// Feature files, `mod.rs` aside, with bare `pub` items (workspace path, count).
const BARE_PUB: &[(&str, usize)] = &[
    ("crates/alpheus-daemon/src/features/auto/config.rs", 5),
    ("crates/alpheus-daemon/src/features/auto/headset.rs", 5),
    ("crates/alpheus-daemon/src/features/auto/night.rs", 14),
    ("crates/alpheus-daemon/src/features/auto/night/ramp.rs", 3),
    ("crates/alpheus-daemon/src/features/auto/night/sun.rs", 2),
    ("crates/alpheus-daemon/src/features/auto/power.rs", 9),
    ("crates/alpheus-daemon/src/features/auto/shield.rs", 7),
    ("crates/alpheus-daemon/src/features/battery/bus.rs", 6),
    ("crates/alpheus-daemon/src/features/battery/charge.rs", 11),
    ("crates/alpheus-daemon/src/features/battery/charge/act.rs", 5),
    ("crates/alpheus-daemon/src/features/battery/config.rs", 3),
    ("crates/alpheus-daemon/src/features/battery/panel.rs", 6),
    ("crates/alpheus-daemon/src/features/captures/app.rs", 2),
    ("crates/alpheus-daemon/src/features/captures/deliver.rs", 10),
    ("crates/alpheus-daemon/src/features/captures/encode.rs", 2),
    ("crates/alpheus-daemon/src/features/captures/paths.rs", 7),
    ("crates/alpheus-daemon/src/features/captures/pick.rs", 17),
    ("crates/alpheus-daemon/src/features/captures/record.rs", 10),
    ("crates/alpheus-daemon/src/features/captures/screencopy.rs", 19),
    ("crates/alpheus-daemon/src/features/captures/select.rs", 10),
    ("crates/alpheus-daemon/src/features/captures/tools.rs", 14),
    ("crates/alpheus-daemon/src/features/clipboard/history.rs", 21),
    ("crates/alpheus-daemon/src/features/clipboard/offer.rs", 27),
    ("crates/alpheus-daemon/src/features/displays/control.rs", 20),
    ("crates/alpheus-daemon/src/features/displays/model.rs", 14),
    ("crates/alpheus-daemon/src/features/failed/app.rs", 10),
    ("crates/alpheus-daemon/src/features/launcher/actions.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/calc.rs", 8),
    ("crates/alpheus-daemon/src/features/launcher/config.rs", 8),
    ("crates/alpheus-daemon/src/features/launcher/config/files.rs", 9),
    ("crates/alpheus-daemon/src/features/launcher/config/prefixes.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/config/saved.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/config/sources.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/config/symbols.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/desktop.rs", 13),
    ("crates/alpheus-daemon/src/features/launcher/files.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/files/md5.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/files/mounts.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/files/preview.rs", 16),
    ("crates/alpheus-daemon/src/features/launcher/files/rank.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/files/recent.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/files/show.rs", 6),
    ("crates/alpheus-daemon/src/features/launcher/files/xbel.rs", 7),
    ("crates/alpheus-daemon/src/features/launcher/history.rs", 23),
    ("crates/alpheus-daemon/src/features/launcher/host.rs", 14),
    ("crates/alpheus-daemon/src/features/launcher/host/scan_mail.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/matching.rs", 19),
    ("crates/alpheus-daemon/src/features/launcher/matching/ranker.rs", 9),
    ("crates/alpheus-daemon/src/features/launcher/model.rs", 33),
    ("crates/alpheus-daemon/src/features/launcher/model/choose.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/model/files.rs", 14),
    ("crates/alpheus-daemon/src/features/launcher/model/keys.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/model/processes.rs", 8),
    ("crates/alpheus-daemon/src/features/launcher/model/tools.rs", 20),
    ("crates/alpheus-daemon/src/features/launcher/prefix.rs", 6),
    ("crates/alpheus-daemon/src/features/launcher/processes.rs", 15),
    ("crates/alpheus-daemon/src/features/launcher/processes_app.rs", 11),
    ("crates/alpheus-daemon/src/features/launcher/queries.rs", 12),
    ("crates/alpheus-daemon/src/features/launcher/run.rs", 11),
    ("crates/alpheus-daemon/src/features/launcher/scan.rs", 14),
    ("crates/alpheus-daemon/src/features/launcher/socket.rs", 22),
    ("crates/alpheus-daemon/src/features/launcher/sources.rs", 17),
    ("crates/alpheus-daemon/src/features/launcher/surface.rs", 8),
    ("crates/alpheus-daemon/src/features/launcher/symbols.rs", 10),
    ("crates/alpheus-daemon/src/features/launcher/symbols/fold.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/symbols/rank.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/symbols/tone.rs", 1),
    ("crates/alpheus-daemon/src/features/launcher/tools/app.rs", 16),
    ("crates/alpheus-daemon/src/features/launcher/tools/binds/describe.rs", 2),
    ("crates/alpheus-daemon/src/features/launcher/tools/catalog.rs", 29),
    ("crates/alpheus-daemon/src/features/launcher/tools/catalog/blocked.rs", 6),
    ("crates/alpheus-daemon/src/features/launcher/tools/config.rs", 21),
    ("crates/alpheus-daemon/src/features/launcher/tools/diag.rs", 15),
    ("crates/alpheus-daemon/src/features/launcher/tools/join.rs", 5),
    ("crates/alpheus-daemon/src/features/launcher/tools/nav/steps.rs", 17),
    ("crates/alpheus-daemon/src/features/launcher/tools/panel.rs", 20),
    ("crates/alpheus-daemon/src/features/launcher/tools/read.rs", 7),
    ("crates/alpheus-daemon/src/features/launcher/view.rs", 21),
    ("crates/alpheus-daemon/src/features/launcher/view/panel.rs", 3),
    ("crates/alpheus-daemon/src/features/launcher/view/panel/files.rs", 4),
    ("crates/alpheus-daemon/src/features/launcher/view/sheet.rs", 13),
    ("crates/alpheus-daemon/src/features/media/popup.rs", 17),
    ("crates/alpheus-daemon/src/features/notify/app.rs", 4),
    ("crates/alpheus-daemon/src/features/notify/bubbles.rs", 23),
    ("crates/alpheus-daemon/src/features/notify/bubbles_surface.rs", 1),
    ("crates/alpheus-daemon/src/features/notify/dnd.rs", 7),
    ("crates/alpheus-daemon/src/features/notify/panel.rs", 13),
    ("crates/alpheus-daemon/src/features/notify/text.rs", 9),
    ("crates/alpheus-daemon/src/features/osd/surface.rs", 1),
    ("crates/alpheus-daemon/src/features/portal/config.rs", 1),
    ("crates/alpheus-daemon/src/features/privacy/camera.rs", 17),
    ("crates/alpheus-daemon/src/features/quick/bt.rs", 37),
    ("crates/alpheus-daemon/src/features/quick/bt/input.rs", 2),
    ("crates/alpheus-daemon/src/features/quick/dnd.rs", 6),
    ("crates/alpheus-daemon/src/features/quick/draw.rs", 1),
    ("crates/alpheus-daemon/src/features/quick/follow.rs", 17),
    ("crates/alpheus-daemon/src/features/quick/keys.rs", 8),
    ("crates/alpheus-daemon/src/features/quick/more.rs", 7),
    ("crates/alpheus-daemon/src/features/quick/rows.rs", 10),
    ("crates/alpheus-daemon/src/features/quick/secret.rs", 10),
    ("crates/alpheus-daemon/src/features/quick/shield.rs", 21),
    ("crates/alpheus-daemon/src/features/quick/types.rs", 10),
    ("crates/alpheus-daemon/src/features/quick/vpn.rs", 32),
    ("crates/alpheus-daemon/src/features/settings/app.rs", 1),
    ("crates/alpheus-daemon/src/features/settings/apply.rs", 1),
    ("crates/alpheus-daemon/src/features/settings/class.rs", 1),
    ("crates/alpheus-daemon/src/features/settings/clock_tick.rs", 4),
    ("crates/alpheus-daemon/src/features/settings/file.rs", 11),
    ("crates/alpheus-daemon/src/features/settings/overlay.rs", 2),
    ("crates/alpheus-daemon/src/features/shield/run.rs", 3),
    ("crates/alpheus-daemon/src/features/shield/usb.rs", 7),
    ("crates/alpheus-daemon/src/features/timer/popup.rs", 18),
    ("crates/alpheus-daemon/src/features/timer/shutdown.rs", 21),
    ("crates/alpheus-daemon/src/features/voice/app.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/app/dictate.rs", 13),
    ("crates/alpheus-daemon/src/features/voice/app/read.rs", 5),
    ("crates/alpheus-daemon/src/features/voice/argv.rs", 1),
    ("crates/alpheus-daemon/src/features/voice/config.rs", 9),
    ("crates/alpheus-daemon/src/features/voice/dictation.rs", 23),
    ("crates/alpheus-daemon/src/features/voice/files.rs", 8),
    ("crates/alpheus-daemon/src/features/voice/lexicon.rs", 9),
    ("crates/alpheus-daemon/src/features/voice/pill.rs", 7),
    ("crates/alpheus-daemon/src/features/voice/reader.rs", 16),
    ("crates/alpheus-daemon/src/features/voice/settings.rs", 11),
    ("crates/alpheus-daemon/src/features/voice/split.rs", 4),
    ("crates/alpheus-daemon/src/features/wallpaper/app.rs", 1),
    ("crates/alpheus-daemon/src/features/wallpaper/decode.rs", 10),
    ("crates/alpheus-daemon/src/features/wallpaper/job.rs", 14),
    ("crates/alpheus-daemon/src/features/wallpaper/surface.rs", 5),
    ("crates/alpheus-daemon/src/features/wifi/attempt.rs", 8),
    ("crates/alpheus-daemon/src/features/wifi/follow.rs", 7),
    ("crates/alpheus-daemon/src/features/wifi/rows.rs", 7),
];

/// The bare `pub` fields of the brace structs in a text.
pub fn pub_fields(text: &str) -> usize {
    let view = blanked(&production_code_without_comments(text));
    let b = view.as_bytes();
    let mut total = 0;
    for (at, _) in view.match_indices("struct ") {
        if at > 0 && is_ident(b[at - 1]) {
            continue;
        }
        let Some(end) = view[at..].find(['{', ';', '(']).map(|i| at + i).filter(|i| b[*i] == b'{') else { continue };
        let close = close_of(b, end);
        total += fields_in(&b[end + 1..close]);
    }
    total
}

/// The `pub name:` at the first level of a struct body.
fn fields_in(body: &[u8]) -> usize {
    let (mut depth, mut count) = (0usize, 0);
    for (i, c) in body.iter().enumerate() {
        match c {
            b'{' | b'(' | b'[' | b'<' => depth += 1,
            b'}' | b')' | b']' | b'>' => depth = depth.saturating_sub(1),
            b'p' if depth == 0 && body[i..].starts_with(b"pub ") && (i == 0 || !is_ident(body[i - 1])) => {
                let name = &body[i + 4..];
                let len = name.iter().take_while(|n| is_ident(**n)).count();
                count += usize::from(len > 0 && name[len..].starts_with(b":") && !name[len..].starts_with(b"::"));
            }
            _ => {}
        }
    }
    count
}

/// The lines that open a bare `pub` item.
pub fn bare_pub(text: &str) -> usize {
    const KINDS: [&str; 7] = ["fn", "struct", "enum", "const", "static", "type", "trait"];
    production_code_without_comments(text)
        .lines()
        .filter(|line| {
            let Some(rest) = line.trim_start().strip_prefix("pub ") else { return false };
            let mut words = rest.split_whitespace().skip_while(|w| matches!(*w, "async" | "unsafe" | "extern"));
            words.next().is_some_and(|w| KINDS.contains(&w.split(['<', '(']).next().unwrap_or(w)))
        })
        .count()
}

fn measured(count: impl Fn(&str, &str) -> usize) -> Found {
    production_files(None).into_iter().map(|(rel, text)| (rel.clone(), count(&rel, &text))).filter(|(_, n)| *n > CEILING).collect()
}

fn feature_pub(rel: &str, text: &str) -> usize {
    if rel.starts_with(FEATURES) && !rel.ends_with("/mod.rs") { bare_pub(text) } else { 0 }
}

#[test]
fn no_struct_gets_a_new_public_field() {
    let (over, _) =
        compare(&measured(|_, t| pub_fields(t)), PUB_FIELDS, CEILING, SLACK, "make the field private and give the type a method");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_public_field_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(|_, t| pub_fields(t)), PUB_FIELDS, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn a_feature_file_gets_no_new_bare_pub_item() {
    let (over, _) = compare(&measured(feature_pub), BARE_PUB, CEILING, SLACK, "narrow it to `pub(super)` or `pub(crate)`");
    assert!(over.is_empty(), "\n{}", over.join("\n"));
}

#[test]
fn the_bare_pub_list_holds_no_stale_entry() {
    let (_, stale) = compare(&measured(feature_pub), BARE_PUB, CEILING, SLACK, "");
    assert!(stale.is_empty(), "\n{}", stale.join("\n"));
}

#[test]
fn only_a_bare_pub_field_of_a_brace_struct_counts() {
    let text = "pub struct A {\n    pub a: u8,\n    pub(crate) b: u8,\n    c: Vec<std::collections::HashMap<u8, u8>>,\n    pub d: Option<u8>,\n}\npub struct T(pub u8);\n// struct C { pub x: u8 }\nenum E { V { pub_like: u8 } }\n";
    assert_eq!(pub_fields(text), 2);
}

#[test]
fn a_nested_type_s_fields_are_not_the_struct_s() {
    assert_eq!(pub_fields("struct A {\n    f: fn(pub_x: u8) -> u8,\n    g: Box<dyn Fn(u8)>,\n}\n"), 0);
}

#[test]
fn a_bare_pub_item_is_counted_and_a_narrowed_one_is_not() {
    let text = "pub fn a() {}\npub(crate) fn b() {}\npub async fn c() {}\npub struct D;\npub use x::y;\npub mod m;\npub const E: u8 = 1;\n    pub unsafe fn f() {}\npub a: u8,\n// pub fn g() {}\n";
    assert_eq!(bare_pub(text), 5);
}
