//! The application launcher: one more pair of layer-shell surfaces of the daemon, built at open and
//! freed at close. This folder is the glue: the host, the Wayland side, Open folder's call. The pure
//! half (matching, model, run, view, the Tools menu) is `alpheus-launcher`; the sources it lists
//! (desktop entries, history, symbols, recent files, ...) are `alpheus-launcher-kit`.
//!
//! See: docs/features/launcher.md and docs/decisions.md ("Nothing of the launcher stays resident while it
//! is closed", "A launched program is never a child of the bar").

pub use alpheus_config::launcher as config;
mod host;
pub mod show;
mod surface;

pub use alpheus_launcher::matching::{Hit, Mode, Ranker, Source, ToolHitRow};
pub use alpheus_launcher::model::{Activation, ClipEdit, Launcher, Origin, Outcome};
#[cfg(test)]
pub(crate) use alpheus_launcher::queries::path_for as query_history_path;
pub use config::LauncherConfig;
pub(crate) use host::{launcher_scan_mail, launcher_windows_changed, load_history};
pub use show::ShowRun;
pub use surface::OpenLauncher;
pub(crate) use surface::Out;
pub(crate) use surface::launcher_configured;

/// Test helpers shared by the launcher's modules.
#[cfg(test)]
pub(crate) mod testing {
    pub(crate) use alpheus_base::testing::TempDir;
}
