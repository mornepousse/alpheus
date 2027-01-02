//! alpheus-launch — the bridge to the launcher that lives inside
//! `alpheus-demon` (docs/features/launcher.md). No Wayland, no fonts: it sends one request on
//! `$XDG_RUNTIME_DIR/alpheus-launcher.sock` and waits for the answer.
//!
//! `--dmenu` keeps `fuzzel --dmenu`'s contract, so scripts switch without
//! other changes: the chosen line on stdout and exit 0; Escape → nothing,
//! exit 1; anything wrong (another menu open, bad usage, no answer) → a
//! message on stderr, exit 2. One code of its own: 3 when the daemon is
//! unreachable (not running) or too old for a flag it was sent (`--index`/`--password`/`--visible`/`--columns`
//! and the later ones, `--failed-refresh` among them), the only cases where a caller may fall
//! back to another menu.
//!
//! Never:
//! - grow: std and alpheus-common only — no Wayland, no fonts, no TUI, no D-Bus, no matcher and no
//!   keyboard library (`alpheus_launch_stays_tiny`, in the foundation's boundaries.rs), because
//!   this runs on every key press and in every script menu;
//! - wait for ever: every verb but `--dmenu` gives up after two seconds, and exit code 3 is the one
//!   a script falls back on (docs/cli.md).
//!
//! See: docs/cli.md (every verb, option and exit code), docs/features/launcher.md.

use alpheus_ipc::launcher_ipc::limits::REPLY_TIMEOUT;
use std::time::Duration;

pub const EXIT_OK: i32 = 0;
/// dmenu cancelled (fuzzel's contract).
pub const EXIT_CANCELLED: i32 = 1;
/// busy (another menu open), usage error, protocol error or no answer, input too large.
pub const EXIT_ERROR: i32 = 2;
/// the daemon is unreachable: no socket, connection refused (not running). The only
/// code on which callers (a menu script, for one) fall back to another menu.
pub const EXIT_UNREACHABLE: i32 = 3;
/// toggle/close: give up waiting for "done" after this. (Client side; the daemon's
/// own `socket::REPLY_TIMEOUT` bounds its reply writes, so a stuck client cannot hold the daemon.)
pub const CLIENT_REPLY_TIMEOUT: Duration = REPLY_TIMEOUT;

pub mod args;
pub mod client;
