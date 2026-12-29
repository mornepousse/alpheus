//! `BuiltinAction`, what a built-in tool does.

use alpheus_config::panels::toggle::Toggle;
use alpheus_ipc::diagnostics::query::preset::Preset;
use alpheus_ipc::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_ipc::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;

/// What a built-in does when chosen. Run by `app.rs`, after the box closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinAction {
    /// The quick panel at that row or detail (`--quick <word>`).
    Quick(QuickVerb),
    /// Do-not-disturb, toggled.
    Dnd,
    /// A `[quick]` toggle's command.
    Toggle(Toggle),
    /// The Wi-Fi QR card (`alpheus-wifi-qr`, from the `$PATH` or beside the daemon), run with no argument.
    WifiQr,
    /// The control center's tab named by the id after `tab.` (see `Builtin::tab_slug`).
    Tab,
    Notes,
    Timer,
    /// The scheduled shutdown: its choices are the durations (and a cancel), see `alpheus_bar::launch::shutdown::shutdown_labels`.
    Shutdown,
    Clipboard,
    Emoji,
    Lock,
    Power,
    Reload,
    /// The network scans (`diag/mod.rs`): a fixed choice, then the typed target.
    Scan,
    /// `udevadm monitor` and the kernel journal, in the held terminal.
    UsbEvents,
    /// `[tools.builtin] usb_reset`, in the held terminal.
    UsbReset,
    /// The control center's Diag tab opened on this preset.
    Preset(Preset),
    /// The kill list (`--kill`).
    Kill,
    /// A capture verb of the daemon (`--capture <word>`), replayed after the box closed.
    Capture(CaptureVerb),
    /// The wallpaper folder's images by name (`[wallpaper]`): the chosen one is drawn by the daemon.
    Wallpaper,
    /// The Keybindings level, listing the compositor's key bindings (`binds/`): opened in the box,
    /// never run.
    Binds,
    /// A bar module's popup (`--popup <word>`), replayed after the box closed.
    Popup(PopupVerb),
}
