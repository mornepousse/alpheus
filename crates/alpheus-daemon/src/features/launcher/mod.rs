//! The application launcher: one more pair of layer-shell surfaces of the daemon, built at open and
//! freed at close. Pure parts first (configuration, history, sources,
//! matching, model, view), the Wayland side last.
//!
//! See: docs/features/launcher.md and docs/decisions.md ("Nothing of the launcher stays resident while it
//! is closed", "A launched program is never a child of the bar").

mod actions;
mod calc;
pub mod config;
pub mod desktop;
pub mod files;
pub mod history;
mod host;
pub mod matching;
pub mod model;
mod prefix;
mod queries;
pub mod run;
pub mod scan;
pub mod sources;
mod surface;
mod symbols;
pub mod view;

pub use config::LauncherConfig;
pub use files::show::ShowRun;
pub use history::History;
#[cfg(test)]
pub(crate) use history::ID_MAX;
pub(crate) use host::{launcher_scan_mail, launcher_windows_changed, load_history, read_config};
pub use matching::{Hit, Mode, Ranker, Source, ToolHitRow};
pub use model::{Activation, Launcher, Origin, Outcome};
#[cfg(test)]
pub(crate) use queries::path_for as query_history_path;
pub use scan::ScanEnv;
pub use sources::{LIST_DEADLINE, MAX_SOURCE_BYTES, MAX_SOURCE_LINES, PATH_JOIN, capture_lines, capture_status};
pub use surface::OpenLauncher;
pub(crate) use surface::Out;
pub(crate) use surface::launcher_configured;

/// Test helpers shared by the launcher's modules.
#[cfg(test)]
pub(crate) mod testing {
    use std::path::{Path, PathBuf};

    /// `$TMPDIR/alpheus-<pid>-<name>`, emptied and created; removed when dropped,
    /// so a test run leaves nothing behind (even when the test fails).
    pub(crate) struct TempDir(PathBuf);

    impl TempDir {
        pub(crate) fn new(name: &str) -> TempDir {
            let d = std::env::temp_dir().join(format!("alpheus-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            TempDir(d)
        }
    }

    impl std::ops::Deref for TempDir {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl AsRef<Path> for TempDir {
        fn as_ref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
