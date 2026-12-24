//! `Header`, the first line of a request: its grammar, and the request a bodiless header stands for.

use super::super::dmenu_flags::DmenuFlags;
use super::super::error::IpcError;
use super::super::limits::MAGIC;
use super::super::request::Request;
use super::super::verbs::capture::CaptureVerb;
use super::super::verbs::center::CenterAsk;
use super::super::verbs::dnd::DndVerb;
use super::super::verbs::dnd_end::DndEnd;
use super::super::verbs::night_set::NightSet;
use super::super::verbs::osd::OsdVerb;
use super::super::verbs::popup::PopupVerb;
use super::super::verbs::quick::QuickVerb;
use super::super::verbs::settings::SettingsVerb;
use super::super::verbs::shield::ShieldVerb;
use super::super::verbs::timer::{TIMER_MAX_SECS, TIMER_MIN_SECS, TimerVerb};
use super::super::verbs::wallpaper::WallpaperVerb;
use super::fields::{cut, number};
use super::words::{parse_center, parse_dmenu_header, parse_settings};
use crate::displays::wire::MAX_OUTPUTS_BODY;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Header {
    Toggle,
    Close,
    Calc,
    Windows,
    Notes,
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

/// The request a header with no body stands for; None for dmenu, which has one.
pub(super) fn bare_request(h: Header) -> Option<Request> {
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
        Header::Dmenu { .. } | Header::OutputsTry { .. } | Header::SettingsValue { .. } => None,
    }
}

/// `<kind> <word>`, the verbs whose one word is a closed list: the word's own parser, else the
/// unknown word named (cut short).
fn parse_word_header(kind: &str, word: &str) -> Result<Header, IpcError> {
    let header = match kind {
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

pub(super) fn parse_header(line: &[u8]) -> Result<Header, IpcError> {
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
        ["osd", word] => {
            OsdVerb::parse(word).map(Header::Osd).ok_or_else(|| IpcError::Malformed(format!("unknown osd word {:?}", cut(word))))
        }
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
        [kind @ ("shield" | "capture" | "wallpaper"), word] => parse_word_header(kind, word),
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

/// A timer's length in seconds, within the timer's limits.
fn timer_seconds(secs: &str) -> Result<u32, IpcError> {
    let secs = number(secs, "timer seconds")?;
    u32::try_from(secs)
        .ok()
        .filter(|s| (TIMER_MIN_SECS..=TIMER_MAX_SECS).contains(s))
        .ok_or_else(|| IpcError::Malformed(format!("timer seconds out of range: {secs}")))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_without_a_word_list_is_an_error_not_a_portal_word() {
        assert!(matches!(parse_word_header("portal", "login"), Ok(Header::PortalLogin)));
        assert!(matches!(parse_word_header("bogus", "cancel"), Err(IpcError::Malformed(_))));
    }
}
