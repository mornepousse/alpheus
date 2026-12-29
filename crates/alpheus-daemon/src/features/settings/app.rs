//! The control center's settings verbs: what `settings`, `check`, `set`, `reset` and the rest answer.
//!
//! The verbs are `settings`, `check`, `set`, `reset`, `reset-page`, `toml` and `apps`, answered
//! from the memory of `SettingsApp` and the configuration in effect. `answer` decides and saves, `request` then carries each changed key to what is running.
//!
//! Never:
//! - save a value that did not pass the very checks of `bar.toml` (the candidate is the
//!   configuration in effect with the one change, through `finish`), or read `bar.toml` again;
//! - write when nothing changes or over a file refused at start, or change the configuration when
//!   the file could not be written;
//! - restart here: a change that starts or stops a source only raises `restart`, the loop ends
//!   after the reply is written (`startup`);
//! - log a value: the verbs log a write failure's kind and nothing else.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (the Settings tab).

use super::apply::apply;
use super::class::restarts;
use super::file::{inline, print, write};
use super::{SettingsApp, overlay};
use super::{launcher, theme};
use crate::wayland::App;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::settings::keys::file::File;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::{self, KEYS, Key};
use alpheus_common::wire::settings::row::Row;
use alpheus_common::wire::settings::{self, SettingsBody};
use alpheus_config::bar::{
    bar_config::BarConfig,
    keys::{get_key, set_key},
    raw::{Raw, finish},
};
use alpheus_settings::settings::saved::Saved;

/// The reply, and the keys whose running value has to follow.
type Answer = (Reply, Vec<&'static Key>);

/// Why nothing is saved while the file on disk was refused at start.
const REFUSED: &str = "settings file unreadable: fix it, then reload the bar";

/// Answers one settings verb, then carries each changed key to what is running. Guarded as the
/// other verbs are: a panic reads the user's values, so it is caught and answered with a fixed word.
pub(crate) fn request(app: &mut App, verb: &SettingsVerb) -> Reply {
    if matches!(verb, SettingsVerb::Apps) {
        return apps_reply(app.notifications().map(|n| n.center().apps()).unwrap_or_default());
    }
    let answered = crate::shell::guard::guarded("settings verb", || answer(&mut app.settings, &mut app.bar.config, verb));
    let Some((reply, changed)) = answered else { return Reply::Error("settings failed".into()) };
    // A change that restarts the daemon is applied by the next start, from the file.
    if !app.settings.restart {
        for key in changed {
            _ = apply(app, key);
        }
    }
    reply
}

/// The apps of the notification history (newest first, each once) as the verb answers them; none
/// without the notification server. Nothing is said of them in the log.
pub(crate) fn apps_reply(apps: Vec<String>) -> Reply {
    settings::encode_apps(&apps).map_or_else(|_| Reply::Error("settings body too large".into()), Reply::Settings)
}

fn fail(words: impl Into<String>) -> Answer {
    (Reply::Error(words.into()), Vec::new())
}

pub(in crate::features::settings) fn answer(s: &mut SettingsApp, config: &mut BarConfig, verb: &SettingsVerb) -> Answer {
    match verb {
        SettingsVerb::List => match settings::encode(&body_of(s, config)) {
            Ok(text) => (Reply::Settings(text), Vec::new()),
            Err(_) => fail("settings body too large"),
        },
        // Answered by `request`, which reaches the notification center.
        SettingsVerb::Apps => (Reply::Settings(String::new()), Vec::new()),
        SettingsVerb::Toml(page) => (Reply::Settings(page_toml(&s.saved, *page)), Vec::new()),
        SettingsVerb::Check { key, value } => match candidate(s, config, key, value) {
            Ok((_, _, next)) => {
                let why = next.and_then(|next| restarts(config, &next));
                (why.map_or(Reply::Done, |why| Reply::Restart(why.into())), Vec::new())
            }
            Err(words) => fail(words),
        },
        SettingsVerb::Set { key, value } => set(s, config, key, value),
        SettingsVerb::Reset(key) => match keys::key(key) {
            Some(key) => reset(s, config, &[key], false),
            None => fail("not a setting"),
        },
        SettingsVerb::ResetPage(page) => reset(s, config, &keys::on_page(*page).collect::<Vec<_>>(), false),
        SettingsVerb::CheckReset(key) => match keys::key(key) {
            Some(key) => reset(s, config, &[key], true),
            None => fail("not a setting"),
        },
        SettingsVerb::CheckResetPage(page) => reset(s, config, &keys::on_page(*page).collect::<Vec<_>>(), true),
    }
}

/// The key, its value as the verb sent it, and the configuration the change would give (None for a
/// launcher key: the open reads it); or the words of the check that refuses it.
fn candidate(
    s: &SettingsApp,
    config: &BarConfig,
    key: &str,
    value: &str,
) -> Result<(&'static Key, toml::Value, Option<BarConfig>), String> {
    let key = keys::key(key).ok_or("not a setting")?;
    if value.contains('\n') {
        return Err("one value on one line".into());
    }
    let mut table: toml::Table = toml::from_str(&format!("v = {value}")).map_err(|_| "not a TOML value")?;
    let value = table.remove("v").ok_or("not a TOML value")?;
    // The launcher's and the theme's keys are checked by their own files' checks: no bar change.
    let refused = match key.file {
        File::Launcher => Some(launcher::refusal(&s.saved, &s.config_dir, key, &value)),
        File::Theme => Some(theme::refusal(key, &value)),
        File::Bar => None,
    };
    if let Some(refused) = refused {
        return refused.map_or(Ok((key, value, None)), Err);
    }
    let mut raw = Raw::from_config(config);
    set_key(&mut raw, key.path, value.clone())?;
    Ok((key, value, Some(finish(raw)?)))
}

/// Validates, saves, and puts the new configuration in effect; a change that starts or stops a
/// source raises `restart`. A file that cannot be written changes nothing.
fn set(s: &mut SettingsApp, config: &mut BarConfig, key: &str, value: &str) -> Answer {
    let (key, value, next) = match candidate(s, config, key, value) {
        Ok(c) => c,
        Err(words) => return fail(words),
    };
    if s.refused {
        return fail(REFUSED);
    }
    if s.saved.get(key) == Some(&value) {
        return (Reply::Done, Vec::new());
    }
    let first = s.base.is_none();
    if first {
        s.base = Some(Box::new(config.clone()));
    }
    let was = s.saved.get(key).cloned();
    s.saved.set(key, value);
    if let Err(e) = write(&s.dir, &s.saved) {
        super::not_saved(e.kind());
        match was {
            Some(v) => s.saved.set(key, v),
            None => _ = s.saved.remove(key),
        }
        if first {
            s.base = None;
        }
        return fail("settings were not saved");
    }
    s.stale.retain(|x| x.key != key.path);
    if let Some(next) = next {
        s.restart |= restarts(config, &next).is_some();
        *config = next;
    }
    (Reply::Done, vec![key])
}

/// Forgets the saved values of `which` and goes back to the file's: the saved ones that stay are
/// laid over `base` again, one key at a time, as at start. `dry` changes nothing and answers
/// `Restart` when the reset would restart the daemon, as a `check` does.
fn reset(s: &mut SettingsApp, config: &mut BarConfig, which: &[&'static Key], dry: bool) -> Answer {
    if s.refused && !dry {
        return fail(REFUSED);
    }
    let present: Vec<&'static Key> = which.iter().copied().filter(|k| s.saved.get(k).is_some()).collect();
    if present.is_empty() {
        return (Reply::Done, Vec::new());
    }
    let mut saved = s.saved.clone();
    for key in &present {
        saved.remove(key);
    }
    let base = s.base.as_deref().unwrap_or(config).clone();
    let (next, stale) = if saved.is_empty() { (base, Vec::new()) } else { overlay(&base, &saved) };
    let why = restarts(config, &next);
    if dry {
        return (why.map_or(Reply::Done, |why| Reply::Restart(why.into())), Vec::new());
    }
    if let Err(e) = write(&s.dir, &saved) {
        super::not_saved(e.kind());
        return fail("settings were not saved");
    }
    if saved.is_empty() {
        s.base = None;
    }
    s.saved = saved;
    s.stale = stale;
    s.restart |= why.is_some();
    *config = next;
    (Reply::Done, present)
}

/// The saved lines of `page`, printed as the settings file prints them.
pub fn page_toml(saved: &Saved, page: Page) -> String {
    let mut of_page = Saved::default();
    for key in keys::on_page(page) {
        if let Some(value) = saved.get(key) {
            of_page.set(key, value.clone());
        }
    }
    let text = print(&of_page);
    // Appearance is theme.toml's: its words have no `[theme]` header, so they paste into the file.
    match (page, text.strip_prefix("[theme]\n")) {
        (Page::Appearance, Some(rest)) => rest.to_string(),
        _ => text,
    }
}

/// The listing: one row per settable key of `bar.toml`, `launcher.toml` and `theme.toml`, with its origin.
pub(crate) fn body_of(s: &SettingsApp, config: &BarConfig) -> SettingsBody {
    let rows = KEYS
        .iter()
        .filter(|k| k.file == File::Bar)
        .filter_map(|key| {
            let origin = s.origin(key, config);
            let stale = s.stale.iter().find(|x| x.key == key.path);
            let shown = match stale {
                Some(_) => s.saved.get(key).cloned(),
                None => get_key(config, key.path),
            }?;
            let value = inline(&shown);
            let file_value = s.file_value(key, config).map(|v| inline(&v)).filter(|f| *f != value);
            let note = stale.map(|x| x.words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect());
            Some(Row { key, origin, value, file_value, note })
        })
        .chain(launcher::rows(&s.saved, &s.config_dir))
        .chain(theme::rows(&s.saved, &s.config_dir))
        .collect();
    SettingsBody { rows, shield: config.shield.configured() }
}
