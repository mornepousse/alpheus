//! Reading the protocol: the server's `RequestDecoder` and the client's `decode_reply`.
//!
//! A request is a header line, then bounded blobs; both sides share the header grammar and the
//! bounded field readers.

use super::dmenu_flags::DmenuFlags;
use super::error::IpcError;
use super::limits::{
    MAGIC, MAX_CUSTOM_ICON, MAX_CUSTOM_TEXT, MAX_CUSTOM_TOOLTIP, MAX_DMENU_BYTES, MAX_ERROR, MAX_FEATURE_BODY, MAX_HEADER, MAX_LINES,
    MAX_NOTES_APPEND, MAX_OSD_ICON, MAX_OSD_LABEL, MAX_OSD_WORD, MAX_PROMPT, MAX_SETTINGS_BODY, MAX_SHIELD_BODY,
};
use super::reply::Reply;
use super::request::Request;
use super::verbs::bar::BarVerb;
use super::verbs::capture::CaptureVerb;
use super::verbs::center::then::CenterThen;
use super::verbs::center::{CenterAsk, center_tab_ok, center_word_ok};
use super::verbs::custom::{CUSTOM_TTL_MAX, CustomHue, CustomVerb, custom_id_ok};
use super::verbs::dnd::DndVerb;
use super::verbs::dnd_end::DndEnd;
use super::verbs::night_set::NightSet;
use super::verbs::osd::OsdVerb;
use super::verbs::osd_show::OsdShow;
use super::verbs::popup::PopupVerb;
use super::verbs::quick::QuickVerb;
use super::verbs::settings::SettingsVerb;
use super::verbs::shield::ShieldVerb;
use super::verbs::timer::{TIMER_MAX_SECS, TIMER_MIN_SECS, TimerVerb};
use super::verbs::wallpaper::WallpaperVerb;
use crate::displays::wire::MAX_OUTPUTS_BODY;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Header {
    Toggle,
    Close,
    Calc,
    Windows,
    Notes,
    NotesAppend {
        body: usize,
    },
    Clipboard,
    ClipboardClear,
    Tools,
    Binds,
    Kill,
    Power,
    Dmenu {
        prompt: Option<usize>,
        body: usize,
        flags: DmenuFlags,
    },
    Dnd(DndVerb),
    DndOn(DndEnd),
    ClearNotifications,
    FailedRefresh,
    Osd(OsdVerb),
    OsdShowLevel {
        percent: u8,
        icon: usize,
    },
    OsdShowText {
        icon: usize,
        label: usize,
        word: usize,
    },
    CustomClear(String),
    Bar(BarVerb),
    CustomSet {
        id: String,
        hue: Option<CustomHue>,
        ttl: Option<u64>,
        icon: usize,
        text: usize,
        tooltip: usize,
    },
    Quick(QuickVerb),
    Popup(PopupVerb),
    Timer(TimerVerb),
    Outputs,
    OutputsTry {
        body: usize,
    },
    OutputsKeep,
    OutputsRevert,
    Shield(ShieldVerb),
    Capture(CaptureVerb),
    Wallpaper(WallpaperVerb),
    Center(CenterAsk),
    Battery,
    BatteryAsk(bool),
    NightLight,
    NightLightSet(NightSet),
    ShieldDevices,
    ShieldAllowId(u32),
    PortalLogin,
    Settings(SettingsVerb),
    /// `settings check|set <key> <len>`: the key is one of the table's.
    SettingsValue {
        check: bool,
        key: &'static str,
        body: usize,
    },
}

/// Incremental decoder (the daemon reads without blocking).
#[derive(Debug, Default)]
pub struct RequestDecoder {
    pub(super) buf: Vec<u8>,
    header: Option<Header>,
    /// '\n' seen in the dmenu body so far (lines = newlines + 1).
    newlines: usize,
    done: bool,
    /// Set to the first error `feed` ever returned; once set, every later
    /// `feed` call returns it again without touching any other state.
    poisoned: Option<IpcError>,
}

impl RequestDecoder {
    pub fn new() -> RequestDecoder {
        RequestDecoder::default()
    }

    /// Ok(Some) once a whole request arrived (extra bytes after it → Malformed);
    /// Ok(None): need more. Limits checked as soon as the header is known; the
    /// line count, which only the body reveals, as the body arrives.
    ///
    /// **After an `Err`, the decoder is poisoned and must be discarded** (or
    /// treated as permanently failed): every later `feed` call returns the
    /// same error again and never yields a request, even if the bytes that
    /// follow would otherwise complete a valid one. A connection that sends
    /// something malformed does not get a second chance mid-stream.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Option<Request>, IpcError> {
        if let Some(e) = &self.poisoned {
            return Err(e.clone());
        }
        match self.feed_inner(bytes) {
            Err(e) => {
                self.poisoned = Some(e.clone());
                Err(e)
            }
            ok => ok,
        }
    }

    fn feed_inner(&mut self, bytes: &[u8]) -> Result<Option<Request>, IpcError> {
        if self.done {
            return if bytes.is_empty() { Ok(None) } else { Err(IpcError::Malformed("bytes after the request".into())) };
        }
        let (header, bytes) = match self.header.clone() {
            Some(h) => (h, bytes),
            None => match self.take_header(bytes)? {
                Some(taken) => taken,
                None => return Ok(None),
            },
        };
        match header {
            Header::Dmenu { prompt, body, flags } => self.dmenu(bytes, prompt, body, flags),
            Header::OutputsTry { body } => match self.fill(bytes, body)? {
                Some(data) => Ok(Some(Request::OutputsTry(text(data, "outputs body")?))),
                None => Ok(None),
            },
            Header::NotesAppend { body } => match self.fill(bytes, body)? {
                Some(data) => Ok(Some(Request::NotesAppend(text(data, "notes append")?))),
                None => Ok(None),
            },
            Header::SettingsValue { check, key, body } => {
                let Some(data) = self.fill(bytes, body)? else { return Ok(None) };
                let value = text(data, "settings value")?;
                if value.is_empty() || value.chars().any(char::is_control) {
                    return Err(IpcError::Malformed("settings value is empty or not one line".into()));
                }
                let (key, value) = (key.to_string(), value);
                Ok(Some(Request::Settings(if check { SettingsVerb::Check { key, value } } else { SettingsVerb::Set { key, value } })))
            }
            Header::OsdShowLevel { percent, icon } => {
                let Some(data) = self.fill(bytes, icon)? else { return Ok(None) };
                let icon = parse_osd_icon(&data)?;
                Ok(Some(Request::OsdShow(OsdShow::Level { icon, percent })))
            }
            Header::OsdShowText { icon, label, word } => {
                let Some(data) = self.fill(bytes, icon + label + word)? else { return Ok(None) };
                let (icon_bytes, rest) = data.split_at(icon);
                let (label_bytes, word_bytes) = rest.split_at(label);
                let icon = parse_osd_icon(icon_bytes)?;
                let label = text(label_bytes.to_vec(), "osd label")?;
                let word = text(word_bytes.to_vec(), "osd word")?;
                if label.is_empty() || label.chars().any(char::is_control) || word.chars().any(char::is_control) {
                    return Err(IpcError::Malformed("osd text is empty or contains control characters".into()));
                }
                Ok(Some(Request::OsdShow(OsdShow::Text { icon, label, word })))
            }
            Header::CustomSet { id, hue, ttl, icon, text: text_len, tooltip: tip_len } => {
                let Some(data) = self.fill(bytes, icon + text_len + tip_len)? else { return Ok(None) };
                let (icon_bytes, rest) = data.split_at(icon);
                let (text_bytes, tip_bytes) = rest.split_at(text_len);
                let icon = parse_osd_icon(icon_bytes)?;
                let slot_text = text(text_bytes.to_vec(), "custom text")?;
                let tooltip = text(tip_bytes.to_vec(), "custom tooltip")?;
                if (icon.is_none() && slot_text.is_empty())
                    || slot_text.chars().any(char::is_control)
                    || tooltip.chars().any(char::is_control)
                {
                    return Err(IpcError::Malformed("custom text is empty or contains control characters".into()));
                }
                Ok(Some(Request::Custom(CustomVerb::Set { id, icon, text: slot_text, hue, tooltip, ttl })))
            }
            bare => {
                if !bytes.is_empty() {
                    return Err(IpcError::Malformed("bytes after the request".into()));
                }
                self.done = true;
                Ok(bare_request(bare))
            }
        }
    }

    /// Reads the header line from `bytes`: the header and what follows it, or None while the line
    /// is not complete. The buffer is sized for the body the header announces.
    fn take_header<'a>(&mut self, bytes: &'a [u8]) -> Result<Option<(Header, &'a [u8])>, IpcError> {
        // Never buffer more than one header line, '\n' included.
        let room = (MAX_HEADER + 1).saturating_sub(self.buf.len());
        let window = &bytes[..bytes.len().min(room)];
        let Some(end) = window.iter().position(|&b| b == b'\n') else {
            self.buf.extend_from_slice(window);
            return if self.buf.len() > MAX_HEADER { Err(IpcError::TooLarge("header")) } else { Ok(None) };
        };
        self.buf.extend_from_slice(&window[..end]);
        let h = parse_header(&self.buf)?;
        self.buf = Vec::new();
        if let Header::Dmenu { prompt, body, .. } = h {
            // Bounded by the header check; the pages are only touched as the body arrives.
            self.buf.reserve_exact(prompt.unwrap_or(0) + body);
        }
        if let Header::OutputsTry { body } | Header::SettingsValue { body, .. } | Header::NotesAppend { body } = h {
            self.buf.reserve_exact(body);
        }
        if let Header::OsdShowLevel { icon, .. } = h {
            self.buf.reserve_exact(icon);
        }
        if let Header::OsdShowText { icon, label, word } = h {
            self.buf.reserve_exact(icon + label + word);
        }
        self.header = Some(h.clone());
        Ok(Some((h, &bytes[end + 1..])))
    }

    /// The dmenu body: the prompt (when announced) then the lines, as `bytes` come.
    fn dmenu(&mut self, bytes: &[u8], prompt: Option<usize>, body: usize, flags: DmenuFlags) -> Result<Option<Request>, IpcError> {
        let prompt_len = prompt.unwrap_or(0);
        let total = prompt_len + body;
        if self.buf.len() + bytes.len() > total {
            return Err(IpcError::Malformed("bytes after the request".into()));
        }
        let start = self.buf.len();
        self.newlines += bytes.iter().enumerate().filter(|&(i, &b)| b == b'\n' && start + i >= prompt_len).count();
        if self.newlines >= MAX_LINES {
            return Err(IpcError::TooLarge("lines"));
        }
        self.buf.extend_from_slice(bytes);
        if self.buf.len() < total {
            return Ok(None);
        }
        self.done = true;
        // One buffer of exactly `total` bytes: the prompt is copied out (≤ MAX_PROMPT),
        // the body becomes the String in place (no second 4 MiB copy).
        let mut data = std::mem::take(&mut self.buf);
        let prompt = match prompt {
            Some(n) => Some(text(data[..n].to_vec(), "prompt")?),
            None => None,
        };
        data.drain(..prompt_len);
        let body = text(data, "dmenu input")?;
        // The dmenu rule: a blank line carries nothing, so it is dropped
        // rather than turned into an empty entry (matches fuzzel/wofi).
        let lines = body.split('\n').filter(|l| !l.is_empty()).map(str::to_string).collect();
        Ok(Some(Request::Dmenu { prompt, lines, flags }))
    }

    /// Adds `bytes` to a body of `want` bytes: None while it is short, the whole body (and the
    /// decoder done) once it is complete; more than `want` bytes is malformed.
    fn fill(&mut self, bytes: &[u8], want: usize) -> Result<Option<Vec<u8>>, IpcError> {
        if self.buf.len() + bytes.len() > want {
            return Err(IpcError::Malformed("bytes after the request".into()));
        }
        self.buf.extend_from_slice(bytes);
        if self.buf.len() < want {
            return Ok(None);
        }
        self.done = true;
        Ok(Some(std::mem::take(&mut self.buf)))
    }

    /// Bytes buffered so far: test-only (the memory-guard tests below),
    /// never read by the daemon itself.
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }
}

/// The request a header with no body stands for; None for dmenu, which has one.
fn bare_request(h: Header) -> Option<Request> {
    match h {
        Header::Toggle => Some(Request::Toggle),
        Header::Close => Some(Request::Close),
        Header::Calc => Some(Request::Calc),
        Header::Windows => Some(Request::Windows),
        Header::Notes => Some(Request::Notes),
        Header::Clipboard => Some(Request::Clipboard),
        Header::ClipboardClear => Some(Request::ClipboardClear),
        Header::Tools => Some(Request::Tools),
        Header::Binds => Some(Request::Binds),
        Header::Kill => Some(Request::Kill),
        Header::Power => Some(Request::Power),
        Header::Dnd(v) => Some(Request::Dnd(v)),
        Header::DndOn(end) => Some(Request::DndOn(end)),
        Header::ClearNotifications => Some(Request::ClearNotifications),
        Header::FailedRefresh => Some(Request::FailedRefresh),
        Header::Osd(v) => Some(Request::Osd(v)),
        Header::CustomClear(id) => Some(Request::Custom(CustomVerb::Clear { id })),
        Header::Bar(v) => Some(Request::Bar(v)),
        Header::Quick(v) => Some(Request::Quick(v)),
        Header::Popup(v) => Some(Request::Popup(v)),
        Header::Timer(v) => Some(Request::Timer(v)),
        Header::Outputs => Some(Request::Outputs),
        Header::OutputsKeep => Some(Request::OutputsKeep),
        Header::OutputsRevert => Some(Request::OutputsRevert),
        Header::Shield(v) => Some(Request::Shield(v)),
        Header::Capture(v) => Some(Request::Capture(v)),
        Header::Wallpaper(v) => Some(Request::Wallpaper(v)),
        Header::Center(ask) => Some(Request::Center(ask)),
        Header::Battery => Some(Request::Battery),
        Header::BatteryAsk(full) => Some(Request::BatteryAsk(full)),
        Header::NightLight => Some(Request::NightLight),
        Header::NightLightSet(v) => Some(Request::NightLightSet(v)),
        Header::ShieldDevices => Some(Request::ShieldDevices),
        Header::ShieldAllowId(id) => Some(Request::ShieldAllowId(id)),
        Header::PortalLogin => Some(Request::PortalLogin),
        Header::Settings(v) => Some(Request::Settings(v)),
        Header::Dmenu { .. }
        | Header::OutputsTry { .. }
        | Header::NotesAppend { .. }
        | Header::SettingsValue { .. }
        | Header::OsdShowLevel { .. }
        | Header::OsdShowText { .. }
        | Header::CustomSet { .. } => None,
    }
}

/// `center [<tab>[ preset=<slug>| tool=<name>]]`: every word of shape `center_word_ok`.
fn parse_center(words: &[&str]) -> Result<CenterAsk, IpcError> {
    let bad = |w: &str| IpcError::Malformed(format!("bad center word {:?}", cut(w)));
    let (tab, then) = match words {
        [] => (None, None),
        [tab] => (Some(*tab), None),
        [tab, then] => (Some(*tab), Some(*then)),
        _ => return Err(IpcError::Malformed("too many center words".into())),
    };
    if let Some(tab) = tab.filter(|t| !center_tab_ok(t)) {
        return Err(bad(tab));
    }
    let then = match then {
        None => None,
        Some(w) => match (w.strip_prefix("preset="), w.strip_prefix("tool=")) {
            (Some(v), _) if center_word_ok(v) => Some(CenterThen::Preset(v.into())),
            (_, Some(v)) if center_word_ok(v) => Some(CenterThen::Tool(v.into())),
            _ => return Err(bad(w)),
        },
    };
    if tab.is_none() && then.is_some() {
        return Err(IpcError::Malformed("center option without a tab".into()));
    }
    Ok(CenterAsk { tab: tab.map(String::from), then })
}

/// `<kind> <word>`, the verbs whose one word is a closed list: the word's own parser, else the
/// unknown word named (cut short).
fn parse_word_header(kind: &str, word: &str) -> Result<Header, IpcError> {
    let header = match kind {
        "bar" => BarVerb::parse(word).map(Header::Bar),
        "shield" if word == "devices" => Some(Header::ShieldDevices),
        "shield" => ShieldVerb::parse(word).map(Header::Shield),
        "battery" => match word {
            "full" => Some(Header::BatteryAsk(true)),
            "keep" => Some(Header::BatteryAsk(false)),
            _ => None,
        },
        "night-light" => NightSet::parse(word).map(Header::NightLightSet),
        "portal" => (word == "login").then_some(Header::PortalLogin),
        "capture" => CaptureVerb::parse(word).map(Header::Capture),
        "wallpaper" => WallpaperVerb::parse(word).map(Header::Wallpaper),
        "popup" => PopupVerb::parse(word).map(Header::Popup),
        _ => None,
    };
    header.ok_or_else(|| IpcError::Malformed(format!("unknown {kind} word {:?}", cut(word))))
}

fn parse_header(line: &[u8]) -> Result<Header, IpcError> {
    let line = std::str::from_utf8(line).map_err(|_| IpcError::Malformed("header is not UTF-8".into()))?;
    let mut words = line.split(' ');
    if words.next() != Some(MAGIC) {
        return Err(IpcError::Malformed(format!("not an alpheus launcher request: {:?}", cut(line))));
    }
    match words.collect::<Vec<_>>().as_slice() {
        ["toggle"] => Ok(Header::Toggle),
        ["close"] => Ok(Header::Close),
        ["calc"] => Ok(Header::Calc),
        ["windows"] => Ok(Header::Windows),
        ["notes"] => Ok(Header::Notes),
        ["notes-append", len] => {
            let body = number(len, "notes append length")?;
            if body == 0 {
                return Err(IpcError::Malformed("notes append text is empty".into()));
            }
            if body > MAX_NOTES_APPEND {
                return Err(IpcError::TooLarge("notes append"));
            }
            Ok(Header::NotesAppend { body })
        }
        ["clipboard"] => Ok(Header::Clipboard),
        ["clipboard-clear"] => Ok(Header::ClipboardClear),
        ["tools"] => Ok(Header::Tools),
        ["binds"] => Ok(Header::Binds),
        ["kill"] => Ok(Header::Kill),
        ["power"] => Ok(Header::Power),
        ["dnd", word] => {
            DndVerb::parse(word).map(Header::Dnd).ok_or_else(|| IpcError::Malformed(format!("unknown do-not-disturb word {:?}", cut(word))))
        }
        ["dnd", "on", "for", secs] => {
            let secs = u32::try_from(number(secs, "do-not-disturb seconds")?)
                .map_err(|_| IpcError::Malformed(format!("do-not-disturb seconds out of range: {:?}", cut(secs))))?;
            Ok(Header::DndOn(DndEnd::For(secs)))
        }
        ["dnd", "on", "until", at] => Ok(Header::DndOn(DndEnd::Until(number(at, "do-not-disturb end")? as u64))),
        ["clear-notifications"] => Ok(Header::ClearNotifications),
        ["failed-refresh"] => Ok(Header::FailedRefresh),
        ["osd", "show", "level", pct, icon] => parse_osd_show_level(pct, icon),
        ["osd", "show", "text", icon, label, word] => parse_osd_show_text(icon, label, word),
        ["osd", word] => {
            OsdVerb::parse(word).map(Header::Osd).ok_or_else(|| IpcError::Malformed(format!("unknown osd word {:?}", cut(word))))
        }
        ["custom", "clear", id] => {
            if !custom_id_ok(id) {
                return Err(IpcError::Malformed(format!("bad custom id {:?}", cut(id))));
            }
            Ok(Header::CustomClear((*id).to_string()))
        }
        ["custom", "set", id, hue, ttl, icon, text, tooltip] => parse_custom_set(id, hue, ttl, icon, text, tooltip),
        ["center", rest @ ..] => parse_center(rest).map(Header::Center),
        ["quick"] => Ok(Header::Quick(QuickVerb::Top)),
        ["quick", word] => {
            QuickVerb::parse(word).map(Header::Quick).ok_or_else(|| IpcError::Malformed(format!("unknown quick word {:?}", cut(word))))
        }
        ["popup", word] => parse_word_header("popup", word),
        ["timer", "start", secs] => timer_seconds(secs).map(|s| Header::Timer(TimerVerb::Start(s))),
        ["timer", "shutdown", secs] => timer_seconds(secs).map(|s| Header::Timer(TimerVerb::Shutdown(s))),
        ["timer", word] => {
            TimerVerb::parse_word(word).map(Header::Timer).ok_or_else(|| IpcError::Malformed(format!("unknown timer word {:?}", cut(word))))
        }
        [kind @ ("bar" | "shield" | "capture" | "wallpaper"), word] => parse_word_header(kind, word),
        ["outputs"] => Ok(Header::Outputs),
        ["outputs-keep"] => Ok(Header::OutputsKeep),
        ["outputs-revert"] => Ok(Header::OutputsRevert),
        ["outputs-try", len] => {
            let body = number(len, "outputs body length")?;
            if body > MAX_OUTPUTS_BODY {
                return Err(IpcError::TooLarge("outputs body"));
            }
            Ok(Header::OutputsTry { body })
        }
        ["dmenu", prompt, body, flags @ ..] => parse_dmenu_header(prompt, body, flags),
        rest => parse_feature_header(rest),
    }
}

/// `osd show level <percent 0..=100> <icon_len 0..=4>`.
fn parse_osd_show_level(pct: &str, icon: &str) -> Result<Header, IpcError> {
    let percent = u8::try_from(number(pct, "osd level")?)
        .ok()
        .filter(|&p| p <= 100)
        .ok_or_else(|| IpcError::Malformed(format!("osd level out of range: {:?}", cut(pct))))?;
    let icon = number(icon, "osd icon length")?;
    if icon > MAX_OSD_ICON {
        return Err(IpcError::TooLarge("osd icon"));
    }
    Ok(Header::OsdShowLevel { percent, icon })
}

/// `osd show text <icon_len 0..=4> <label_len 1..=128> <word_len 0..=32>`.
fn parse_osd_show_text(icon: &str, label: &str, word: &str) -> Result<Header, IpcError> {
    let icon = number(icon, "osd icon length")?;
    if icon > MAX_OSD_ICON {
        return Err(IpcError::TooLarge("osd icon"));
    }
    let label = number(label, "osd label length")?;
    if label == 0 {
        return Err(IpcError::Malformed("osd label is empty".into()));
    }
    if label > MAX_OSD_LABEL {
        return Err(IpcError::TooLarge("osd label"));
    }
    let word = number(word, "osd word length")?;
    if word > MAX_OSD_WORD {
        return Err(IpcError::TooLarge("osd word"));
    }
    Ok(Header::OsdShowText { icon, label, word })
}

/// `custom set <id> <hue|-> <ttl|-> <icon_len> <text_len> <tooltip_len>`.
fn parse_custom_set(id: &str, hue: &str, ttl: &str, icon: &str, text: &str, tooltip: &str) -> Result<Header, IpcError> {
    if !custom_id_ok(id) {
        return Err(IpcError::Malformed(format!("bad custom id {:?}", cut(id))));
    }
    let hue = if hue == "-" {
        None
    } else {
        Some(CustomHue::parse(hue).ok_or_else(|| IpcError::Malformed(format!("unknown custom hue {:?}", cut(hue))))?)
    };
    let ttl = if ttl == "-" {
        None
    } else {
        let secs = number(ttl, "custom ttl")? as u64;
        if !(1..=CUSTOM_TTL_MAX).contains(&secs) {
            return Err(IpcError::Malformed(format!("custom ttl out of range: {secs}")));
        }
        Some(secs)
    };
    let icon = number(icon, "custom icon length")?;
    if icon > MAX_CUSTOM_ICON {
        return Err(IpcError::TooLarge("custom icon"));
    }
    let text = number(text, "custom text length")?;
    if text > MAX_CUSTOM_TEXT {
        return Err(IpcError::TooLarge("custom text"));
    }
    let tooltip = number(tooltip, "custom tooltip length")?;
    if tooltip > MAX_CUSTOM_TOOLTIP {
        return Err(IpcError::TooLarge("custom tooltip"));
    }
    if icon == 0 && text == 0 {
        return Err(IpcError::Malformed("custom slot needs icon or text".into()));
    }
    Ok(Header::CustomSet { id: id.to_string(), hue, ttl, icon, text, tooltip })
}

/// Decodes 0 bytes as `None`, or exactly one non-control UTF-8 character as `Some(ch)`.
fn parse_osd_icon(bytes: &[u8]) -> Result<Option<char>, IpcError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let s = std::str::from_utf8(bytes).map_err(|_| IpcError::Malformed("osd icon is not UTF-8".into()))?;
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_control() => Ok(Some(c)),
        _ => Err(IpcError::Malformed("osd icon must be one character".into())),
    }
}

/// A timer's length in seconds, within the timer's limits.
fn timer_seconds(secs: &str) -> Result<u32, IpcError> {
    let secs = number(secs, "timer seconds")?;
    u32::try_from(secs)
        .ok()
        .filter(|s| (TIMER_MIN_SECS..=TIMER_MAX_SECS).contains(s))
        .ok_or_else(|| IpcError::Malformed(format!("timer seconds out of range: {secs}")))
}

/// `dmenu <prompt length or -> <body length> [flags]`, the lengths checked against their limits.
fn parse_dmenu_header(prompt: &str, body: &str, flags: &[&str]) -> Result<Header, IpcError> {
    let prompt = if prompt == "-" { None } else { Some(number(prompt, "prompt length")?) };
    let body = number(body, "dmenu length")?;
    if prompt.is_some_and(|n| n > MAX_PROMPT) {
        return Err(IpcError::TooLarge("prompt"));
    }
    if body > MAX_DMENU_BYTES {
        return Err(IpcError::TooLarge("dmenu input"));
    }
    Ok(Header::Dmenu { prompt, body, flags: dmenu_flags(flags)? })
}

/// The control center's verbs (`battery`, `night-light`, `shield devices|allow <id>`,
/// `portal login`), then the refusal of any other first word.
fn parse_feature_header(words: &[&str]) -> Result<Header, IpcError> {
    match words {
        ["shield", "allow", id] => Ok(Header::ShieldAllowId(
            u32::try_from(number(id, "shield device id")?)
                .map_err(|_| IpcError::Malformed(format!("shield device id out of range: {:?}", cut(id))))?,
        )),
        [kind @ ("battery" | "night-light" | "portal"), word] => parse_word_header(kind, word),
        ["battery"] => Ok(Header::Battery),
        ["night-light"] => Ok(Header::NightLight),
        ["settings", rest @ ..] => parse_settings(rest),
        [verb, ..] => Err(IpcError::Malformed(format!("unknown request {:?}", cut(verb)))),
        [] => Err(IpcError::Malformed("empty request".into())),
    }
}

/// `settings [apps | reset <key> | reset-page <page> | check-reset <key> | check-reset-page <page> | toml <page> | check|set <key> <len>]`: a key
/// is one of the table's, a page one of its slugs; anything else is refused here, not by the daemon.
fn parse_settings(words: &[&str]) -> Result<Header, IpcError> {
    let key = |k: &str| {
        alpheus_common::settings::keys::key(k)
            .map(|k| k.path)
            .ok_or_else(|| IpcError::Malformed(format!("unknown setting key {:?}", cut(k))))
    };
    let page = |p: &str| {
        alpheus_common::settings::keys::page::Page::from_slug(p)
            .ok_or_else(|| IpcError::Malformed(format!("unknown settings page {:?}", cut(p))))
    };
    match words {
        [] => Ok(Header::Settings(SettingsVerb::List)),
        ["apps"] => Ok(Header::Settings(SettingsVerb::Apps)),
        ["reset", k] => Ok(Header::Settings(SettingsVerb::Reset(key(k)?.to_string()))),
        ["reset-page", p] => Ok(Header::Settings(SettingsVerb::ResetPage(page(p)?))),
        ["check-reset", k] => Ok(Header::Settings(SettingsVerb::CheckReset(key(k)?.to_string()))),
        ["check-reset-page", p] => Ok(Header::Settings(SettingsVerb::CheckResetPage(page(p)?))),
        ["toml", p] => Ok(Header::Settings(SettingsVerb::Toml(page(p)?))),
        [verb @ ("check" | "set"), k, len] => {
            let key = key(k)?;
            let body = number(len, "settings value length")?;
            if body > crate::wire::lines::MAX_LINE {
                return Err(IpcError::TooLarge("settings value"));
            }
            Ok(Header::SettingsValue { check: *verb == "check", key, body })
        }
        _ => Err(IpcError::Malformed("malformed settings request".into())),
    }
}

/// The dmenu header's optional flag words: each at most once, in the documented order.
fn dmenu_flags(words: &[&str]) -> Result<DmenuFlags, IpcError> {
    let mut flags = DmenuFlags::default();
    let mut rest = words;
    if let ["index", tail @ ..] = rest {
        flags.index = true;
        rest = tail;
    }
    if let ["password", tail @ ..] = rest {
        flags.password = true;
        rest = tail;
    }
    if let ["visible", n, tail @ ..] = rest {
        flags.visible = Some(number(n, "visible count")?);
        rest = tail;
    }
    if let ["columns", tail @ ..] = rest {
        flags.columns = true;
        rest = tail;
    }
    match rest {
        [] => Ok(flags),
        [word, ..] => Err(IpcError::Malformed(format!("unknown dmenu flag {:?}", cut(word)))),
    }
}

fn number(s: &str, what: &str) -> Result<usize, IpcError> {
    if s.is_empty() || s.len() > 12 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(IpcError::Malformed(format!("{what} is not a number: {:?}", cut(s))));
    }
    s.parse().map_err(|_| IpcError::Malformed(format!("{what} is not a number: {:?}", cut(s))))
}

fn text(bytes: Vec<u8>, what: &str) -> Result<String, IpcError> {
    String::from_utf8(bytes).map_err(|_| IpcError::Malformed(format!("{what} is not UTF-8")))
}

/// At most 64 characters of peer-supplied text in an error message.
fn cut(s: &str) -> String {
    s.chars().take(64).collect()
}

/// A reply's `<len>` bytes of text: `len` is a number up to `max` (`what` names it when too
/// large or not UTF-8), and `rest` is exactly that long.
fn sized_body(rest: &[u8], len: &str, kind: &str, what: &'static str, max: usize) -> Result<String, IpcError> {
    let n = number(len, &format!("{kind} length"))?;
    if n > max {
        return Err(IpcError::TooLarge(what));
    }
    match rest.len().cmp(&n) {
        std::cmp::Ordering::Less => Err(IpcError::Truncated),
        std::cmp::Ordering::Greater => Err(IpcError::Malformed("bytes after the reply".into())),
        std::cmp::Ordering::Equal => text(rest.to_vec(), what),
    }
}

pub fn decode_reply(bytes: &[u8]) -> Result<Reply, IpcError> {
    let Some(end) = bytes.iter().position(|&b| b == b'\n') else {
        return Err(IpcError::Truncated);
    };
    let line = std::str::from_utf8(&bytes[..end]).map_err(|_| IpcError::Malformed("reply is not UTF-8".into()))?;
    let rest = &bytes[end + 1..];
    let alone = |r: Reply| if rest.is_empty() { Ok(r) } else { Err(IpcError::Malformed("bytes after the reply".into())) };
    match line.split_once(' ') {
        None => match line {
            "done" => alone(Reply::Done),
            "cancelled" => alone(Reply::Cancelled),
            "busy" => alone(Reply::Busy),
            other => Err(IpcError::Malformed(format!("unknown reply {:?}", cut(other)))),
        },
        Some(("error", t)) => {
            if t.len() > MAX_ERROR {
                return Err(IpcError::TooLarge("error text"));
            }
            alone(Reply::Error(t.to_string()))
        }
        Some(("index", "-")) => alone(Reply::Index(None)),
        Some(("index", n)) => {
            let n = number(n, "index")?;
            if n >= MAX_LINES {
                return Err(IpcError::TooLarge("index"));
            }
            alone(Reply::Index(Some(n)))
        }
        Some(("outputs", len)) => Ok(Reply::Outputs(sized_body(rest, len, "outputs", "outputs body", MAX_OUTPUTS_BODY)?)),
        Some(("shield", len)) => Ok(Reply::Shield(sized_body(rest, len, "shield", "shield body", MAX_SHIELD_BODY)?)),
        Some(("chosen", len)) => Ok(Reply::Chosen(sized_body(rest, len, "chosen", "chosen line", MAX_DMENU_BYTES)?)),
        Some(("settings", len)) => Ok(Reply::Settings(sized_body(rest, len, "settings", "settings body", MAX_SETTINGS_BODY)?)),
        Some(("restart", t)) => {
            if t.len() > MAX_ERROR {
                return Err(IpcError::TooLarge("restart reason"));
            }
            alone(Reply::Restart(t.to_string()))
        }
        Some((kind @ ("battery" | "night-light" | "shield-devices"), len)) => {
            let body = sized_body(rest, len, kind, "feature body", MAX_FEATURE_BODY)?;
            Ok(match kind {
                "battery" => Reply::Battery(body),
                "night-light" => Reply::NightLight(body),
                _ => Reply::ShieldDevices(body),
            })
        }
        Some((verb, _)) => Err(IpcError::Malformed(format!("unknown reply {:?}", cut(verb)))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_without_a_word_list_is_an_error_not_a_portal_word() {
        assert!(matches!(parse_word_header("portal", "login"), Ok(Header::PortalLogin)));
        assert!(matches!(parse_word_header("bogus", "cancel"), Err(IpcError::Malformed(_))));
    }
}
