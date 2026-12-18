//! The launcher's wire protocol, shared by `alpheus-launch` (client) and
//! `alpheus-demon` (server) over `$XDG_RUNTIME_DIR/alpheus-launcher.sock`.
//! Std only, no serde: one header line, then (dmenu only) two
//! length-prefixed blobs. Every size is bounded and checked as soon as it is
//! known, so a hostile or broken client can never make the daemon buffer
//! more than `MAX_HEADER + MAX_PROMPT + MAX_DMENU_BYTES` bytes.
//!
//! Never:
//! - spell the socket's path out: `socket_path` builds it, so the client and the server cannot
//!   drift (`the_launcher_socket_is_bound_only_in_socket_rs`, in the daemon's guardrails);
//! - read an unbounded field: every size is checked as it is read, because the peer may be any
//!   program on the machine (the socket is owner-only, mode 0600, and the uid is checked);
//! - add a dependency: std only, so `alpheus-launch` stays tiny (`alpheus_launch_stays_tiny`).
//!
//! See: docs/cli.md (`alpheus-launch`'s verbs and exit codes), docs/features/launcher.md.

use crate::displays::wire::MAX_OUTPUTS_BODY;
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod verbs;
pub use verbs::*;
mod decode;
pub use decode::{RequestDecoder, decode_reply};
mod client;
pub use client::{exchange, exchange_waiting};

pub const SOCKET_NAME: &str = "alpheus-launcher.sock";
pub const MAGIC: &str = "alpheus-launcher/1";
/// Header line, magic included, '\n' excluded.
pub const MAX_HEADER: usize = 256;
pub const MAX_PROMPT: usize = 1024;
/// Whole dmenu body (lines joined by '\n').
pub const MAX_DMENU_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_LINES: usize = 100_000;
/// `error` reply text, one line.
pub const MAX_ERROR: usize = 512;

/// How long a client waits for the answer to every request but dmenu (which waits for the person).
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(2);
/// `outputs-try` is answered once the compositor has answered the configuration (the daemon's
/// watchdog is 5 s).
pub const OUTPUTS_TRY_TIMEOUT: Duration = Duration::from_secs(7);
/// `shield status` runs the blocked-devices read (its own bound is 2 s) before it answers.
pub const STATUS_TIMEOUT: Duration = Duration::from_secs(4);
/// The `shield status` text, in bytes.
pub const MAX_SHIELD_BODY: usize = 16 * 1024;
/// The most a battery, night light, Shield device or voice reply carries (`wire/`).
pub const MAX_FEATURE_BODY: usize = 8 * 1024;
/// The most a settings reply carries (the rules and the trusted Wi-Fi names are the long lines).
pub const MAX_SETTINGS_BODY: usize = 32 * 1024;
/// The longest voice name `voice-set voice` carries (and `[voice] voices` allows).
pub const MAX_VOICE_NAME: usize = 48;
/// What a verb whose daemon side is not built yet answers; the client shows it as is.
pub const NOT_YET: &str = "not yet";

pub fn socket_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join(SOCKET_NAME)
}

/// `--dmenu`'s options that change what the daemon does: optional trailing words of the dmenu
/// header, so a request with none is a plain dmenu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DmenuFlags {
    /// `--index`: answer the chosen line's position on standard input (`Reply::Index`), not its text.
    pub index: bool,
    /// `--password`: the input drawn as one `•` per character, no list, the text never logged
    /// nor kept.
    pub password: bool,
    /// `--visible N`: with the query empty, only the first N lines are listed; typing searches
    /// them all. None: every line.
    pub visible: Option<usize>,
}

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
    /// Reading aloud: answered Done, or an error naming why it was refused (off, nothing being
    /// read, dictation running). An older daemon refuses it as an unknown request.
    Read(ReadVerb),
    /// Dictation: answered Done, or an error when it is off. An older daemon refuses it as an
    /// unknown request.
    Dictate(DictateVerb),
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
    /// The Voice tab's settings: answered `Reply::Voice`.
    VoiceSettings,
    /// Changes what the Voice tab saves: answered Done, or an error.
    VoiceSet(VoiceSet),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// toggle / close / dnd / clear-notifications / osd / quick handled.
    Done,
    /// dmenu: the chosen line, or the typed text when nothing matched.
    Chosen(String),
    /// dmenu with `index`: the chosen line's 0-based position in the order the client sent the
    /// lines; None for typed text that matched no line (the client prints -1, as fuzzel does).
    Index(Option<usize>),
    /// dmenu: Escape, toggle, close, focus lost, output gone.
    Cancelled,
    /// dmenu refused: another dmenu is already open.
    Busy,
    Error(String),
    /// `outputs`: the encoded snapshot (`displays::wire::encode_snapshot`).
    Outputs(String),
    /// `shield status`: the text to print (`MAX_SHIELD_BODY` bytes at most).
    Shield(String),
    /// `battery`: the encoded body (`wire::battery`).
    Battery(String),
    /// `night-light`: the encoded body (`wire::night`).
    NightLight(String),
    /// `shield devices`: the encoded body (`wire::shield`).
    ShieldDevices(String),
    /// `voice-settings`: the encoded body (`wire::voice`).
    Voice(String),
    /// `settings`, `settings apps`, `settings toml`: the encoded body (`wire::settings`).
    Settings(String),
    /// `settings check` of a change that makes the daemon restart itself: why, in one phrase.
    Restart(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcError {
    TooLarge(&'static str),
    Malformed(String),
    /// The peer closed before a whole message arrived.
    Truncated,
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpcError::TooLarge(what) => write!(f, "{what} too large"),
            IpcError::Malformed(m) => write!(f, "malformed message: {m}"),
            IpcError::Truncated => write!(f, "message cut short"),
        }
    }
}

/// `center[ <tab>][ preset=<word>| tool=<word>]\n`.
fn encode_center(ask: &CenterAsk) -> Vec<u8> {
    let mut line = format!("{MAGIC} center");
    if let Some(tab) = &ask.tab {
        line.push(' ');
        line.push_str(tab);
    }
    match &ask.then {
        Some(CenterThen::Preset(w)) => line.push_str(&format!(" preset={w}")),
        Some(CenterThen::Tool(w)) => line.push_str(&format!(" tool={w}")),
        None => {}
    }
    line.push('\n');
    line.into_bytes()
}

/// Wire format (all text UTF-8). A `<…Verb>` stands for that enum's `word()`:
///
/// ```text
/// alpheus-launcher/1 toggle|close|calc|windows|notes|tools|binds|kill|power\n
/// alpheus-launcher/1 clipboard|clipboard-clear\n
/// alpheus-launcher/1 dnd <DndVerb>\n
/// alpheus-launcher/1 dnd on for <secs>\n | alpheus-launcher/1 dnd on until <unix time>\n
/// alpheus-launcher/1 clear-notifications|failed-refresh\n
/// alpheus-launcher/1 osd <OsdVerb>\n
/// alpheus-launcher/1 quick\n | alpheus-launcher/1 quick <QuickVerb>\n
/// alpheus-launcher/1 timer <TimerVerb>\n          (start and shutdown: timer start|shutdown <secs>\n)
/// alpheus-launcher/1 shield <ShieldVerb>\n
/// alpheus-launcher/1 capture <CaptureVerb>\n
/// alpheus-launcher/1 wallpaper <WallpaperVerb>\n
/// alpheus-launcher/1 read <ReadVerb>\n | alpheus-launcher/1 dictate <DictateVerb>\n
/// alpheus-launcher/1 center[ <tab>][ preset=<word>| tool=<word>]\n
/// alpheus-launcher/1 outputs|outputs-keep|outputs-revert\n
/// alpheus-launcher/1 battery\n | battery full|keep\n | night-light\n | night-light auto|on|off\n
/// alpheus-launcher/1 shield devices\n | shield allow <id>\n | portal login\n
/// alpheus-launcher/1 voice-settings\n | voice-set speed <n>\n | voice-set reset\n
/// alpheus-launcher/1 voice-set voice <name_len>\n<name bytes>
/// alpheus-launcher/1 settings\n | settings apps\n | settings reset <key>\n | settings check-reset <key>\n | settings reset-page|check-reset-page|toml <page>\n
/// alpheus-launcher/1 settings check|set <key> <value_len>\n<one line of TOML>
/// alpheus-launcher/1 outputs-try <body_len>\n<body bytes>
/// alpheus-launcher/1 dmenu <prompt_len|-> <body_len>[ index][ password][ visible <N>]\n<prompt bytes><body bytes>
/// ```
///
/// body = lines joined by '\n' (no trailing '\n'). The flag words (`DmenuFlags`) are optional,
/// each at most once and in this order: a client that sends none is a plain dmenu, so the
/// header stays `alpheus-launcher/1`; a daemon older than the flags refuses them as malformed
/// (an `error` reply, exit 2), never misreads them. Lines are expected not to
/// contain '\n' themselves (`numbered_lines` guarantees it), but this is not
/// enforced here: a line that does is split consistently with decoding, not
/// refused, because the wire format has no other way to tell "one line
/// holding a newline" from "two lines" — the same rule the decoder already
/// applies (and the decoder also drops the empty lines this can produce,
/// the dmenu rule). Sizes are the caller's to check against the MAX_*
/// limits (the decoder refuses what exceeds them).
pub fn encode_request(r: &Request) -> Vec<u8> {
    match r {
        Request::Toggle => format!("{MAGIC} toggle\n").into_bytes(),
        Request::Close => format!("{MAGIC} close\n").into_bytes(),
        Request::Calc => format!("{MAGIC} calc\n").into_bytes(),
        Request::Windows => format!("{MAGIC} windows\n").into_bytes(),
        Request::Notes => format!("{MAGIC} notes\n").into_bytes(),
        Request::Clipboard => format!("{MAGIC} clipboard\n").into_bytes(),
        Request::ClipboardClear => format!("{MAGIC} clipboard-clear\n").into_bytes(),
        Request::Tools => format!("{MAGIC} tools\n").into_bytes(),
        Request::Binds => format!("{MAGIC} binds\n").into_bytes(),
        Request::Kill => format!("{MAGIC} kill\n").into_bytes(),
        Request::Power => format!("{MAGIC} power\n").into_bytes(),
        Request::Dnd(v) => format!("{MAGIC} dnd {}\n", v.word()).into_bytes(),
        Request::DndOn(DndEnd::For(secs)) => format!("{MAGIC} dnd on for {secs}\n").into_bytes(),
        Request::DndOn(DndEnd::Until(at)) => format!("{MAGIC} dnd on until {at}\n").into_bytes(),
        Request::ClearNotifications => format!("{MAGIC} clear-notifications\n").into_bytes(),
        Request::FailedRefresh => format!("{MAGIC} failed-refresh\n").into_bytes(),
        Request::Osd(v) => format!("{MAGIC} osd {}\n", v.word()).into_bytes(),
        Request::Quick(v) => match v.word() {
            Some(w) => format!("{MAGIC} quick {w}\n").into_bytes(),
            None => format!("{MAGIC} quick\n").into_bytes(),
        },
        Request::Popup(v) => format!("{MAGIC} popup {}\n", v.word()).into_bytes(),
        Request::Timer(TimerVerb::Start(secs)) => format!("{MAGIC} timer start {secs}\n").into_bytes(),
        Request::Timer(TimerVerb::Shutdown(secs)) => format!("{MAGIC} timer shutdown {secs}\n").into_bytes(),
        Request::Timer(v) => format!("{MAGIC} timer {}\n", v.word()).into_bytes(),
        Request::Shield(v) => format!("{MAGIC} shield {}\n", v.word()).into_bytes(),
        Request::Capture(v) => format!("{MAGIC} capture {}\n", v.word()).into_bytes(),
        Request::Wallpaper(v) => format!("{MAGIC} wallpaper {}\n", v.word()).into_bytes(),
        Request::Read(v) => format!("{MAGIC} read {}\n", v.word()).into_bytes(),
        Request::Dictate(v) => format!("{MAGIC} dictate {}\n", v.word()).into_bytes(),
        Request::Center(ask) => encode_center(ask),
        Request::Outputs => format!("{MAGIC} outputs\n").into_bytes(),
        Request::OutputsKeep => format!("{MAGIC} outputs-keep\n").into_bytes(),
        Request::OutputsRevert => format!("{MAGIC} outputs-revert\n").into_bytes(),
        Request::OutputsTry(body) => {
            let mut out = format!("{MAGIC} outputs-try {}\n", body.len()).into_bytes();
            out.extend_from_slice(body.as_bytes());
            out
        }
        Request::Dmenu { prompt, lines, flags } => {
            let body = lines.join("\n");
            let prompt_len = prompt.as_ref().map_or_else(|| "-".to_string(), |p| p.len().to_string());
            let index = if flags.index { " index" } else { "" };
            let password = if flags.password { " password" } else { "" };
            let visible = flags.visible.map_or_else(String::new, |n| format!(" visible {n}"));
            let mut out = format!("{MAGIC} dmenu {prompt_len} {}{index}{password}{visible}\n", body.len()).into_bytes();
            if let Some(p) = prompt {
                out.extend_from_slice(p.as_bytes());
            }
            out.extend_from_slice(body.as_bytes());
            out
        }
        other => encode_feature_request(other),
    }
}

/// The control center's verbs (the arm of `encode_request` for every request it does not list);
/// `every_new_request_round_trips` and the daemon's exhaustive tripwire keep a new variant from
/// falling through unseen.
fn encode_feature_request(r: &Request) -> Vec<u8> {
    match r {
        Request::Battery => format!("{MAGIC} battery\n").into_bytes(),
        Request::BatteryAsk(full) => format!("{MAGIC} battery {}\n", if *full { "full" } else { "keep" }).into_bytes(),
        Request::NightLight => format!("{MAGIC} night-light\n").into_bytes(),
        Request::NightLightSet(v) => format!("{MAGIC} night-light {}\n", v.word()).into_bytes(),
        Request::ShieldDevices => format!("{MAGIC} shield devices\n").into_bytes(),
        Request::ShieldAllowId(id) => format!("{MAGIC} shield allow {id}\n").into_bytes(),
        Request::PortalLogin => format!("{MAGIC} portal login\n").into_bytes(),
        Request::VoiceSettings => format!("{MAGIC} voice-settings\n").into_bytes(),
        Request::VoiceSet(VoiceSet::Speed(n)) => format!("{MAGIC} voice-set speed {n}\n").into_bytes(),
        Request::VoiceSet(VoiceSet::Reset) => format!("{MAGIC} voice-set reset\n").into_bytes(),
        Request::VoiceSet(VoiceSet::Voice(name)) => {
            let mut out = format!("{MAGIC} voice-set voice {}\n", name.len()).into_bytes();
            out.extend_from_slice(name.as_bytes());
            out
        }
        Request::Settings(v) => encode_settings(v),
        _ => Vec::new(),
    }
}

/// `settings`'s verbs: the value of `check` and `set` follows its length, as `voice-set voice`'s name.
fn encode_settings(v: &SettingsVerb) -> Vec<u8> {
    match v {
        SettingsVerb::List => format!("{MAGIC} settings\n").into_bytes(),
        SettingsVerb::Apps => format!("{MAGIC} settings apps\n").into_bytes(),
        SettingsVerb::Reset(key) => format!("{MAGIC} settings reset {key}\n").into_bytes(),
        SettingsVerb::ResetPage(page) => format!("{MAGIC} settings reset-page {}\n", page.slug()).into_bytes(),
        SettingsVerb::CheckReset(key) => format!("{MAGIC} settings check-reset {key}\n").into_bytes(),
        SettingsVerb::CheckResetPage(page) => format!("{MAGIC} settings check-reset-page {}\n", page.slug()).into_bytes(),
        SettingsVerb::Toml(page) => format!("{MAGIC} settings toml {}\n", page.slug()).into_bytes(),
        SettingsVerb::Check { key, value } | SettingsVerb::Set { key, value } => {
            let word = if matches!(v, SettingsVerb::Check { .. }) { "check" } else { "set" };
            let mut out = format!("{MAGIC} settings {word} {key} {}\n", value.len()).into_bytes();
            out.extend_from_slice(value.as_bytes());
            out
        }
    }
}

/// ```text
/// done\n | cancelled\n | busy\n | error <text>\n
/// chosen <len>\n<bytes> | outputs <len>\n<bytes> | shield <len>\n<bytes>
/// battery <len>\n<bytes> | night-light <len>\n<bytes> | shield-devices <len>\n<bytes> | voice <len>\n<bytes>
/// settings <len>\n<bytes> | restart <reason>\n
/// index <n>\n | index -\n
/// ```
pub fn encode_reply(r: &Reply) -> Vec<u8> {
    match r {
        Reply::Done => b"done\n".to_vec(),
        Reply::Chosen(s) => {
            let mut out = format!("chosen {}\n", s.len()).into_bytes();
            out.extend_from_slice(s.as_bytes());
            out
        }
        Reply::Cancelled => b"cancelled\n".to_vec(),
        Reply::Busy => b"busy\n".to_vec(),
        Reply::Index(Some(i)) => format!("index {i}\n").into_bytes(),
        Reply::Index(None) => b"index -\n".to_vec(),
        Reply::Error(t) => format!("error {}\n", one_line(t)).into_bytes(),
        Reply::Outputs(s) => {
            let mut out = format!("outputs {}\n", s.len()).into_bytes();
            out.extend_from_slice(s.as_bytes());
            out
        }
        Reply::Shield(s) => sized("shield", s),
        Reply::Battery(s) => sized("battery", s),
        Reply::NightLight(s) => sized("night-light", s),
        Reply::ShieldDevices(s) => sized("shield-devices", s),
        Reply::Voice(s) => sized("voice", s),
        Reply::Settings(s) => sized("settings", s),
        Reply::Restart(t) => format!("restart {}\n", one_line(t)).into_bytes(),
    }
}

/// `<kind> <len>\n<bytes>`.
fn sized(kind: &str, body: &str) -> Vec<u8> {
    let mut out = format!("{kind} {}\n", body.len()).into_bytes();
    out.extend_from_slice(body.as_bytes());
    out
}

/// Control characters become spaces; cut to MAX_ERROR bytes on a char boundary.
fn one_line(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars().map(|c| if c.is_control() { ' ' } else { c }) {
        if out.len() + c.len_utf8() > MAX_ERROR {
            break;
        }
        out.push(c);
    }
    out
}

/// Writes zeros over all of `v`'s allocation, its spare capacity included (`len` becomes the
/// capacity), so a secret's bytes do not outlive it in freed memory. Safe code only, no
/// dependency: `resize` writes the spare capacity, `black_box` keeps the writes from being
/// elided before the free.
pub fn zero(v: &mut Vec<u8>) {
    v.fill(0);
    let capacity = v.capacity();
    v.resize(capacity, 0);
    std::hint::black_box(&mut *v);
}

/// Empties `s` after overwriting its bytes (`zero`): `--password`'s text, where practical.
pub fn wipe(s: &mut String) {
    let mut bytes = std::mem::take(s).into_bytes();
    zero(&mut bytes);
}

/// dmenu stdin → lines: split on '\n', one trailing '\r' stripped per line,
/// empty lines dropped, invalid UTF-8 replaced (U+FFFD) by the caller before.
#[cfg(test)]
fn split_lines(input: &str) -> Vec<String> {
    numbered_lines(input).map(|(_, l)| l.to_string()).collect()
}

/// The input's non-empty lines (split on `\n`, a trailing `\r` dropped), each with its position
/// among all the input's lines (from 0), the dropped empty ones counted: fuzzel keeps empty lines as entries, so its `--index` counts them.
pub fn numbered_lines(input: &str) -> impl Iterator<Item = (usize, &str)> {
    input.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).enumerate().filter(|(_, l)| !l.is_empty())
}

#[cfg(test)]
mod tests;
