//! alpheus-common: the foundation the TUI and the daemon share, with no display dependency.
//!
//! It is shared by the TUI (`alpheus`) and the
//! resident daemon (`alpheus-demon`): injectable executor, configuration,
//! theme, the backends' errors. What only the shell and the control center share is in
//! `alpheus-ipc`. No display dependency (neither ratatui nor Wayland): checked by
//! tests/boundaries.rs.
//!
//! Never:
//! - depend on a display library: neither ratatui nor Wayland may appear in this crate's tree
//!   (`the_foundation_carries_no_display_dependency`, `the_tui_does_not_carry_wayland`,
//!   `the_daemon_does_not_carry_ratatui`, `dbus_stays_in_the_daemon`, in tests/boundaries.rs);
//! - run a tool directly: everything goes through the injectable executor, which the tests replace
//!   with a fake.
//!
//! See: docs/ARCHITECTURE.md ("Crates", "The foundation and the client"), AGENTS.md ("The code").

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod backends;
pub mod config;
pub mod exec;
pub mod files;
pub mod local_time;
pub mod paths;
pub mod process;
pub mod secret;
pub mod settings;
#[cfg(any(test, feature = "testing"))]
#[allow(clippy::unwrap_used, clippy::expect_used, reason = "test helpers: a broken fixture must fail its test")]
pub mod temp_path;
pub mod text;
pub mod theme;
#[cfg(any(test, feature = "testing"))]
#[allow(clippy::expect_used, clippy::panic, reason = "test helpers: a broken lookup must fail its test")]
pub mod workspace;
