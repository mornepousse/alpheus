//! `Context`, what the session offers when the catalog is built.

use crate::tools::catalog::clip::Clip;
use crate::tools::catalog::program::Program;

/// What decides which built-ins show: plain booleans, so the
/// rule is testable with no `App`. The glue fills it from `bar.toml`, `[tools] reload` and the
/// three answers of `join.rs`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Context<'a> {
    /// `quick` in `modules`.
    pub quick: bool,
    /// `notifications` in `modules`.
    pub notifications: bool,
    /// `timer` in `modules`.
    pub timer: bool,
    /// `[quick] keep_awake.toggle` set.
    pub keep_awake: bool,
    /// `[quick] night_light.toggle` set.
    pub night_light: bool,
    /// `alpheus-wifi-qr` is on the `$PATH` or beside the daemon.
    pub wifi_qr: bool,
    /// `[quick] lock` set.
    pub lock: bool,
    /// Any of `[quick]` lock, logout, reboot, poweroff set.
    pub session: bool,
    /// The shield hook says so.
    pub shield: bool,
    /// The clipboard history: available, off, or on without a protocol.
    pub clipboard: Clip,
    /// The diagnostics hook says so.
    pub diagnostics: bool,
    /// `nmap` is on the `$PATH`.
    pub nmap: bool,
    /// `[tools.builtin] usb_reset` is set.
    pub usb_reset: bool,
    /// `timer` in `modules` and `[quick] poweroff` set: the shutdown can be scheduled.
    pub shutdown: bool,
    /// The time left of the shutdown pending, in milliseconds: its first choice cancels it.
    pub shutdown_left: Option<u64>,
    /// The compositor offers screencopy: the Captures entries show.
    pub captures: bool,
    /// A recording runs: "Stop recording" shows, and the two "Record" rows hide.
    pub recording: bool,
    /// `[captures] annotate`'s program: unset, found, or missing.
    pub annotate: Program<'a>,
    /// `[captures] ocr`'s program: unset, found, or missing.
    pub ocr: Program<'a>,
    /// `[captures] record`'s program: unset, found, or missing.
    pub record: Program<'a>,
    /// `[wallpaper]` is set (its folder resolved; whether it is there is the reader thread's to find).
    pub wallpaper: bool,
    /// The session's compositor is one whose key bindings `binds/` reads (Mango, Sway).
    pub binds: bool,
}
