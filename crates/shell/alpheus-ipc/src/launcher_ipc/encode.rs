//! Writing the protocol: a request's and a reply's bytes, every free text made one bounded line.

use super::limits::{MAGIC, MAX_ERROR};
use super::reply::Reply;
use super::request::Request;
use super::verbs::center::CenterAsk;
use super::verbs::center::then::CenterThen;
use super::verbs::custom::CustomVerb;
use super::verbs::dnd_end::DndEnd;
use super::verbs::osd_show::OsdShow;
use super::verbs::settings::SettingsVerb;
use super::verbs::timer::TimerVerb;
use std::fmt::Write as _;

/// `center[ <tab>][ preset=<word>| tool=<word>]\n`.
fn encode_center(ask: &CenterAsk) -> Vec<u8> {
    let mut line = format!("{MAGIC} center");
    if let Some(tab) = &ask.tab {
        line.push(' ');
        line.push_str(tab);
    }
    match &ask.then {
        Some(CenterThen::Preset(w)) => _ = write!(line, " preset={w}"),
        Some(CenterThen::Tool(w)) => _ = write!(line, " tool={w}"),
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
/// alpheus-launcher/1 bar <BarVerb>\n
/// alpheus-launcher/1 dnd <DndVerb>\n
/// alpheus-launcher/1 dnd on for <secs>\n | alpheus-launcher/1 dnd on until <unix time>\n
/// alpheus-launcher/1 clear-notifications|failed-refresh\n
/// alpheus-launcher/1 osd <OsdVerb>\n
/// alpheus-launcher/1 quick\n | alpheus-launcher/1 quick <QuickVerb>\n
/// alpheus-launcher/1 timer <TimerVerb>\n          (start and shutdown: timer start|shutdown <secs>\n)
/// alpheus-launcher/1 shield <ShieldVerb>\n
/// alpheus-launcher/1 capture <CaptureVerb>\n
/// alpheus-launcher/1 wallpaper <WallpaperVerb>\n
/// alpheus-launcher/1 center[ <tab>][ preset=<word>| tool=<word>]\n
/// alpheus-launcher/1 outputs|outputs-keep|outputs-revert\n
/// alpheus-launcher/1 battery\n | battery full|keep\n | night-light\n | night-light auto|on|off\n
/// alpheus-launcher/1 shield devices\n | shield allow <id>\n | portal login\n
/// alpheus-launcher/1 settings\n | settings apps\n | settings reset <key>\n | settings check-reset <key>\n | settings reset-page|check-reset-page|toml <page>\n
/// alpheus-launcher/1 settings check|set <key> <value_len>\n<one line of TOML>
/// alpheus-launcher/1 outputs-try <body_len>\n<body bytes>
/// alpheus-launcher/1 dmenu <prompt_len|-> <body_len>[ index][ password][ visible <N>][ columns]\n<prompt bytes><body bytes>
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
        Request::NotesAppend(body) => {
            let mut out = format!("{MAGIC} notes-append {}\n", body.len()).into_bytes();
            out.extend_from_slice(body.as_bytes());
            out
        }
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
        Request::OsdShow(show) => encode_osd_show(show),
        Request::Custom(v) => encode_custom(v),
        Request::Bar(v) => format!("{MAGIC} bar {}\n", v.word()).into_bytes(),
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
            let columns = if flags.columns { " columns" } else { "" };
            let mut out = format!("{MAGIC} dmenu {prompt_len} {}{index}{password}{visible}{columns}\n", body.len()).into_bytes();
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
        Request::Settings(v) => encode_settings(v),
        _ => Vec::new(),
    }
}

/// `osd show level <percent> <icon_len>\n<icon>` or `osd show text <icon_len> <label_len> <word_len>\n<icon><label><word>`.
fn encode_osd_show(show: &OsdShow) -> Vec<u8> {
    let mut icon_buf = [0u8; 4];
    match show {
        OsdShow::Level { icon, percent } => {
            let icon_s = icon.map_or("", |c| c.encode_utf8(&mut icon_buf));
            let mut out = format!("{MAGIC} osd show level {percent} {}\n", icon_s.len()).into_bytes();
            out.extend_from_slice(icon_s.as_bytes());
            out
        }
        OsdShow::Text { icon, label, word } => {
            let icon_s = icon.map_or("", |c| c.encode_utf8(&mut icon_buf));
            let mut out = format!("{MAGIC} osd show text {} {} {}\n", icon_s.len(), label.len(), word.len()).into_bytes();
            out.extend_from_slice(icon_s.as_bytes());
            out.extend_from_slice(label.as_bytes());
            out.extend_from_slice(word.as_bytes());
            out
        }
    }
}

/// `custom clear <id>\n` or `custom set <id> <hue|-> <ttl|-> <icon_len> <text_len> <tooltip_len>\n<icon><text><tooltip>`.
fn encode_custom(v: &CustomVerb) -> Vec<u8> {
    let mut icon_buf = [0u8; 4];
    match v {
        CustomVerb::Clear { id } => format!("{MAGIC} custom clear {id}\n").into_bytes(),
        CustomVerb::Set { id, icon, text, hue, tooltip, ttl } => {
            let icon_s = icon.map_or("", |c| c.encode_utf8(&mut icon_buf));
            let hue_w = hue.map_or("-", |h| h.word());
            let ttl_w = ttl.map_or_else(|| "-".to_string(), |s| s.to_string());
            let mut out =
                format!("{MAGIC} custom set {id} {hue_w} {ttl_w} {} {} {}\n", icon_s.len(), text.len(), tooltip.len()).into_bytes();
            out.extend_from_slice(icon_s.as_bytes());
            out.extend_from_slice(text.as_bytes());
            out.extend_from_slice(tooltip.as_bytes());
            out
        }
    }
}

/// `settings`'s verbs: the value of `check` and `set` follows its length.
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
/// battery <len>\n<bytes> | night-light <len>\n<bytes> | shield-devices <len>\n<bytes>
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
