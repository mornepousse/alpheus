//! `Join`, the answers of the features built beside the menu, and the catalog's `Context` made of them.

use alpheus_base::files::images::resolve_dir;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_config::panels::toggle::Toggle;
use alpheus_config::wallpaper::WallpaperConfig;
use alpheus_config::{bar::bar_config::BarConfig, bar::module_id::ModuleId};
use alpheus_launcher::tools::catalog::clip::Clip;
use alpheus_launcher::tools::catalog::context::Context;
use alpheus_launcher::tools::catalog::program::Program;
use std::path::{Path, PathBuf};

/// The three answers of `join.rs` (the clipboard, the shield, the diagnostics tab), and whether
/// `nmap` is on the `$PATH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Join {
    pub shield: bool,
    pub clipboard: Clip,
    pub diagnostics: bool,
    pub nmap: bool,
    /// The native night light is there (`[auto] night_light`, and the compositor's gamma global bound).
    pub night: bool,
}

/// What decides which built-ins show, from the configs and what the app knows.
pub fn context(bar: &BarConfig, launcher: &LauncherConfig, timer: bool, join: Join) -> Context<'static> {
    Context {
        quick: bar.modules.contains(&ModuleId::Quick),
        notifications: bar.modules.contains(&ModuleId::Notifications),
        timer,
        keep_awake: !Toggle::KeepAwake.config(&bar.quick).toggle.is_empty(),
        night_light: join.night || !Toggle::NightLight.config(&bar.quick).toggle.is_empty(),
        wifi_qr: false,
        lock: !bar.quick.lock.is_empty(),
        session: alpheus_bar::layout::segments::any_power_rows(bar),
        shield: join.shield,
        clipboard: join.clipboard,
        diagnostics: join.diagnostics,
        nmap: join.nmap,
        usb_reset: !launcher.tools.builtin.usb_reset.is_empty(),
        shutdown: timer && !bar.quick.poweroff.is_empty(),
        shutdown_left: None,
        // The captures' own answers are the daemon's, added by `tools_context`.
        captures: false,
        recording: false,
        annotate: Program::Unset,
        ocr: Program::Unset,
        record: Program::Unset,
        // Set by `tools_catalog` from `[wallpaper]` alone (no syscall), which sets it.
        wallpaper: false,
        // The session's compositor is the daemon's, added by `tools_context`.
        binds: false,
    }
}

/// The folder the Wallpaper built-in lists: `[wallpaper] dir`, resolved. Never a
/// syscall on the event loop (a network folder that hangs would freeze the bar): a missing or
/// unreadable folder is found by the `Job::Folder` on the reader thread, whose fixed note says so
/// and whose level shows empty. None, with nothing read, while `[wallpaper]` is off.
pub fn wallpaper_folder(w: &WallpaperConfig, home: Option<&Path>) -> Option<PathBuf> {
    if !w.enabled() {
        return None;
    }
    resolve_dir(&w.dir, home)
}
