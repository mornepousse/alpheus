//! `Request`, what a client asks the daemon over the launcher socket.

use super::dmenu_flags::DmenuFlags;
use super::limits::{OUTPUTS_TRY_TIMEOUT, REPLY_TIMEOUT, STATUS_TIMEOUT};
use super::verbs::bar::BarVerb;
use super::verbs::capture::CaptureVerb;
use super::verbs::center::CenterAsk;
use super::verbs::custom::CustomVerb;
use super::verbs::dnd::DndVerb;
use super::verbs::dnd_end::DndEnd;
use super::verbs::night_set::NightSet;
use super::verbs::osd::OsdVerb;
use super::verbs::osd_show::OsdShow;
use super::verbs::popup::PopupVerb;
use super::verbs::quick::QuickVerb;
use super::verbs::settings::SettingsVerb;
use super::verbs::shield::ShieldVerb;
use super::verbs::timer::TimerVerb;
use super::verbs::wallpaper::WallpaperVerb;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Toggle,
    Close,
    /// Opens the launcher as a calculator with no scan (a second one, or a toggle, closes it).
    Calc,
    /// Opens the window switcher (the previous window selected), or steps to the next one when it is open.
    Windows,
    /// Toggles the quick notepad: answered Done (the pad is no module: it is
    /// always available). An older daemon refuses it as an unknown request.
    Notes,
    /// Appends text to the active notepad tab without opening the pad (`--notes-append`): answered
    /// Done, or Error when empty, full, read-only or unsaved. An older daemon refuses it as an
    /// unknown request.
    NotesAppend(String),
    /// Opens the clipboard history in the launcher. An older daemon refuses it as
    /// an unknown request.
    Clipboard,
    /// Empties the clipboard history, pins kept: answered Done, or an error when
    /// the history is off.
    ClipboardClear,
    /// Opens the Tools menu in the launcher, or closes it. An older daemon refuses
    /// it as an unknown request.
    Tools,
    /// Opens the Tools menu's Keybindings level alone in the launcher, or closes it: an error when
    /// no dialect reads the session's compositor. An older daemon refuses it as an unknown request.
    Binds,
    /// Opens the kill list (the user's processes) in the launcher, or closes it. An older daemon
    /// refuses it as an unknown request.
    Kill,
    /// Toggles the ⏻ power menu under the bar's right end: answered Done, or an
    /// error when no `[quick]` session command is set. An older daemon refuses it as an unknown request.
    Power,
    Dmenu {
        prompt: Option<String>,
        lines: Vec<String>,
        flags: DmenuFlags,
    },
    /// The notifications module's do-not-disturb: answered Done.
    Dnd(DndVerb),
    /// Do-not-disturb on, ending at `DndEnd`: answered Done. An older daemon
    /// refuses it as an unknown `dnd` request.
    DndOn(DndEnd),
    /// Empties the notification history: answered Done.
    ClearNotifications,
    /// Reads the failed-unit counts again now: answered Done, also with the
    /// module off (nothing read). An older daemon refuses it as an unknown request.
    FailedRefresh,
    /// The OSD: read the backlight once and show it. Answered Done, also with the
    /// module off or no backlight (nothing shown).
    Osd(OsdVerb),
    /// The OSD: show a script-supplied gauge or text pill (`--osd show`). Answered Done, also with
    /// the module off (nothing shown). An older daemon refuses it as an unknown request.
    OsdShow(OsdShow),
    /// A push update or clear for a declared custom bar slot (`--custom <id>`). Answered Done when
    /// applied or when the `custom` module is off; Error when `custom` is on and the id is unknown.
    /// An older daemon refuses it as an unknown request.
    Custom(CustomVerb),
    /// The bar's visibility (`--bar toggle|show|hide`): answered Done. An older daemon refuses it
    /// as an unknown request.
    Bar(BarVerb),
    /// The quick settings panel: toggled, at the volume row with `sound`. Answered
    /// Done, also with the module off (nothing opens).
    Quick(QuickVerb),
    /// A bar module's left click, from a key: answered Done, or an error when the module is not
    /// on the bar. An older daemon refuses it as an unknown request.
    Popup(PopupVerb),
    /// The focus timer: answered Done, or an error when the module is not in `modules`.
    /// An older daemon refuses it as an unknown `timer` request.
    Timer(TimerVerb),
    /// The Displays tab: the snapshot of the heads, answered
    /// `Reply::Outputs`.
    Outputs,
    /// Tries a desired state (`displays::wire::encode_desired`): answered Done once applied, Error
    /// when refused.
    OutputsTry(String),
    /// Keeps the trial that is open: answered Done.
    OutputsKeep,
    /// Reverts the trial that is open: answered Done.
    OutputsRevert,
    /// Shield mode: answered Done, `Reply::Shield` for `status`, Cancelled for an
    /// escaped picker. An older daemon refuses it as an unknown request.
    Shield(ShieldVerb),
    /// The captures: answered Done, also when the selector could not open. An older daemon
    /// refuses it as an unknown request.
    Capture(CaptureVerb),
    /// The wallpaper picker: answered Done once the image was asked of the daemon (a decode that fails is logged), or an error when `[wallpaper]`
    /// is off or the folder holds no image. An older daemon refuses it as an unknown request.
    Wallpaper(WallpaperVerb),
    /// The managed terminal window: started, focused, closed or switched to a tab by the daemon.
    /// Answered Done. An older daemon refuses it as an unknown request.
    Center(CenterAsk),
    /// The Power tab's battery section: answered `Reply::Battery`. An older daemon refuses it as
    /// an unknown request.
    Battery,
    /// `battery full` (true) charges to 100 % once, `battery keep` (false) ends that: answered
    /// Done, or an error naming why it is refused.
    BatteryAsk(bool),
    /// The Displays tab's night light: answered `Reply::NightLight`.
    NightLight,
    /// Sets the night light's switch: answered Done.
    NightLightSet(NightSet),
    /// The blocked USB devices, listed: answered `Reply::ShieldDevices`. An older daemon refuses
    /// it as an unknown shield word.
    ShieldDevices,
    /// Allows one device of the last listing, by its id: answered Done, or an error.
    ShieldAllowId(u32),
    /// Opens the captive portal's page, as the bubble's click does: answered Done.
    PortalLogin,
    /// The control center's settings: answered `Reply::Settings` (a listing, the apps, a page's
    /// TOML), `Reply::Restart` (a check of a change that restarts the bar), or Done / an error.
    Settings(SettingsVerb),
}

impl Request {
    /// How long a client waits for the reply: None for dmenu, which waits for the person.
    pub fn reply_timeout(&self) -> Option<Duration> {
        match self {
            // The Shield picker waits for the person, as dmenu does.
            Request::Dmenu { .. } | Request::Shield(ShieldVerb::Allow) => None,
            Request::OutputsTry(_) => Some(OUTPUTS_TRY_TIMEOUT),
            Request::Shield(ShieldVerb::Status) | Request::ShieldDevices => Some(STATUS_TIMEOUT),
            _ => Some(REPLY_TIMEOUT),
        }
    }
}
