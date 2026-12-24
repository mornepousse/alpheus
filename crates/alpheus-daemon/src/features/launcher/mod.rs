//! The application launcher: one more pair of layer-shell surfaces of the daemon, built at open and
//! freed at close. This folder is the glue: the host, the Wayland side, Open folder's call. The pure
//! half (matching, model, run, view, the Tools menu) is `alpheus-launcher`; the sources it lists
//! (desktop entries, history, symbols, recent files, ...) are `alpheus-launcher-kit`.
//!
//! See: docs/features/launcher.md and docs/decisions.md ("Nothing of the launcher stays resident while it
//! is closed", "A launched program is never a child of the bar").

mod host;
pub mod show;
mod surface;

pub(crate) use host::{launcher_windows_changed, open::load_history, scan_mail::launcher_scan_mail};
pub use show::ShowRun;
pub use surface::OpenLauncher;
pub(crate) use surface::draw::launcher_configured;
pub(crate) use surface::out::Out;
