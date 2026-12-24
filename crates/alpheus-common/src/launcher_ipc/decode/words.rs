//! The headers whose words need their own grammar: `center`, `dmenu`, `settings`.

use super::super::dmenu_flags::DmenuFlags;
use super::super::error::IpcError;
use super::super::limits::{MAX_DMENU_BYTES, MAX_PROMPT};
use super::super::verbs::center::then::CenterThen;
use super::super::verbs::center::{CenterAsk, center_tab_ok, center_word_ok};
use super::super::verbs::settings::SettingsVerb;
use super::fields::{cut, number};
use super::header::Header;

/// `center [<tab>[ preset=<slug>| tool=<name>]]`: every word of shape `center_word_ok`.
pub(super) fn parse_center(words: &[&str]) -> Result<CenterAsk, IpcError> {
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

/// `dmenu <prompt length or -> <body length> [flags]`, the lengths checked against their limits.
pub(super) fn parse_dmenu_header(prompt: &str, body: &str, flags: &[&str]) -> Result<Header, IpcError> {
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

/// `settings [apps | reset <key> | reset-page <page> | check-reset <key> | check-reset-page <page> | toml <page> | check|set <key> <len>]`: a key
/// is one of the table's, a page one of its slugs; anything else is refused here, not by the daemon.
pub(super) fn parse_settings(words: &[&str]) -> Result<Header, IpcError> {
    let key = |k: &str| {
        crate::settings::keys::key(k).map(|k| k.path).ok_or_else(|| IpcError::Malformed(format!("unknown setting key {:?}", cut(k))))
    };
    let page = |p: &str| {
        crate::settings::keys::page::Page::from_slug(p).ok_or_else(|| IpcError::Malformed(format!("unknown settings page {:?}", cut(p))))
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
    match rest {
        [] => Ok(flags),
        [word, ..] => Err(IpcError::Malformed(format!("unknown dmenu flag {:?}", cut(word)))),
    }
}
