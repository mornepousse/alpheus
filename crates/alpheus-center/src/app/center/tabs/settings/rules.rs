//! The per-app rules of the Notifications page as a list of rows: each rule reads `Fictional Chat ·
//! mute · low`, `←`/`→` choose its action, `Enter` its urgency, `Delete` removes it and
//! `Shift+↑`/`Shift+↓` moves it (the first match wins). The list is saved whole after each change.
//!
//! Never:
//! - send a rule the daemon would refuse for what this file can tell (no action and no urgency,
//!   an urgency on a drop): the step does not happen;
//! - decide what a name matches: the app is the one the daemon listed, or the text typed.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::rows::unquote;
use crate::app::center::App;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::state::item::Item;
use alpheus_common::wire::settings::quote;

/// The rules key's path, and how many rules the daemon keeps.
pub const KEY: &str = "notifications.rules";
pub const MAX: usize = 32;

/// The actions `←`/`→` go through, and the urgencies `Enter` cycles.
const ACTIONS: [Option<&str>; 3] = [None, Some("mute"), Some("drop")];

const URGENCIES: [Option<&str>; 4] = [None, Some("low"), Some("normal"), Some("critical")];

/// Words of the rows' hint, under the selected rule.
pub const HINT: &str = "←/→ action · Enter urgency · x deletes · Shift+↑/↓ moves";

/// One `[[notifications.rules]]` entry as the daemon words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub app: String,
    pub action: Option<String>,
    pub urgency: Option<String>,
}

impl Rule {
    /// The row's text: the app, then what the rule does.
    pub fn text(&self) -> String {
        let mut t = self.app.clone();
        for part in [&self.action, &self.urgency].into_iter().flatten() {
            t.push_str(" · ");
            t.push_str(part);
        }
        t
    }
}

/// The rules of a one-line TOML array of inline tables; what is not one reads as none.
pub fn of(raw: &str) -> Vec<Rule> {
    let Some(inner) = raw.trim().strip_prefix('[').and_then(|r| r.strip_suffix(']')) else { return Vec::new() };
    let (mut out, mut at, mut depth, mut quoted, mut escaped) = (Vec::new(), 0, 0, false, false);
    for (i, c) in inner.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '{' if !quoted => {
                if depth == 0 {
                    at = i + 1;
                }
                depth += 1;
            }
            '}' if !quoted && depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    out.extend(rule_of(&inner[at..i]));
                }
            }
            _ => {}
        }
    }
    out
}

/// One table's fields: `action = "mute", app = "x"`.
fn rule_of(fields: &str) -> Option<Rule> {
    let (mut app, mut action, mut urgency) = (None, None, None);
    let (mut at, mut quoted, mut escaped) = (0, false, false);
    let mut cut = |piece: &str| {
        let (name, value) = piece.split_once('=')?;
        let value = unquote(value.trim())?;
        match name.trim() {
            "app" => app = Some(value),
            "action" => action = Some(value),
            "urgency" => urgency = Some(value),
            _ => {}
        }
        Some(())
    };
    for (i, c) in fields.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ',' if !quoted => {
                cut(&fields[at..i]);
                at = i + 1;
            }
            _ => {}
        }
    }
    cut(&fields[at..]);
    Some(Rule { app: app?, action, urgency })
}

/// The one-line TOML of `rules`, the fields in the daemon's (alphabetical) order.
pub fn value(rules: &[Rule]) -> String {
    let tables: Vec<String> = rules
        .iter()
        .map(|r| {
            let mut fields = Vec::new();
            if let Some(a) = &r.action {
                fields.push(format!("action = {}", quote(a)));
            }
            fields.push(format!("app = {}", quote(&r.app)));
            if let Some(u) = &r.urgency {
                fields.push(format!("urgency = {}", quote(u)));
            }
            format!("{{ {} }}", fields.join(", "))
        })
        .collect();
    format!("[{}]", tables.join(", "))
}

/// The rules of `raw` and a new one for `app` at the end: muted until the person chooses.
pub fn appended(raw: &str, app: &str) -> String {
    let mut rules = of(raw);
    rules.push(Rule { app: app.to_string(), action: Some("mute".into()), urgency: None });
    value(&rules)
}

/// `rule` with its action moved `dir` places; None at an end, or when the rule would be empty.
fn acted(rule: &Rule, dir: i8) -> Option<Rule> {
    let at = ACTIONS.iter().position(|a| *a == rule.action.as_deref())?;
    let to = ACTIONS.get(at.checked_add_signed(isize::from(dir))?)?;
    if to.is_none() && rule.urgency.is_none() {
        return None;
    }
    let urgency = if *to == Some("drop") { None } else { rule.urgency.clone() };
    Some(Rule { action: to.map(Into::into), urgency, ..rule.clone() })
}

/// `rule` with its next urgency, round the list; None when a drop (it takes none).
fn urged(rule: &Rule) -> Option<Rule> {
    if rule.action.as_deref() == Some("drop") {
        return None;
    }
    let at = URGENCIES.iter().position(|u| *u == rule.urgency.as_deref())?;
    (1..=URGENCIES.len())
        .map(|n| URGENCIES[(at + n) % URGENCIES.len()])
        .find(|u| u.is_some() || rule.action.is_some())
        .map(|u| Rule { urgency: u.map(Into::into), ..rule.clone() })
}

/// The rows' texts of the list in `raw`.
pub fn texts(raw: &str) -> Vec<String> {
    of(raw).iter().map(Rule::text).collect()
}

/// How many rules `raw` holds (the daemon's cap is 32).
pub fn count(raw: &str) -> usize {
    of(raw).len()
}

/// Saves `change` of the rule `at`, when it gives one.
fn change(app: &mut App, at: usize, change: impl FnOnce(&Rule) -> Option<Rule>) {
    let Some(key) = alpheus_common::settings::keys::key(KEY) else { return };
    let mut rules = of(app.settings.raw(KEY).unwrap_or(""));
    let Some(new) = rules.get(at).and_then(change) else { return };
    if rules[at] == new {
        return;
    }
    rules[at] = new;
    app.settings_send(key, value(&rules));
}

/// `←`/`→` on a rule: its action.
pub(super) fn adjust(app: &mut App, at: usize, dir: i8) {
    change(app, at, |r| acted(r, dir));
}

/// Enter on a rule: its next urgency.
pub(super) fn activate(app: &mut App, at: usize) {
    change(app, at, urged);
}

/// `Shift+↑`/`Shift+↓` on a rule: one place, the cursor following it.
pub(super) fn move_rule(app: &mut App, at: usize, up: bool) {
    let Some(key) = alpheus_common::settings::keys::key(KEY) else { return };
    let rules = of(app.settings.raw(KEY).unwrap_or(""));
    let to = if up { at.checked_sub(1) } else { Some(at + 1) };
    let Some(to) = to.filter(|t| *t < rules.len() && at < rules.len()) else { return };
    let mut v = rules;
    v.swap(at, to);
    app.settings_send(key, value(&v));
    app.focus = (app.focus + to).saturating_sub(at);
}

/// Delete on a rule.
pub(super) fn delete(app: &mut App, at: usize) -> bool {
    let Some(key) = alpheus_common::settings::keys::key(KEY) else { return false };
    let mut rules = of(app.settings.raw(KEY).unwrap_or(""));
    if at >= rules.len() {
        return false;
    }
    rules.remove(at);
    app.settings_send(key, value(&rules));
    app.clamp_focus();
    true
}

/// The cursor on the last rule (the one just added), its list open.
pub(super) fn focus_last(app: &mut App) {
    app.settings.open = Some(KEY);
    let n = count(app.settings.raw(KEY).unwrap_or(""));
    if let Some(i) = n.checked_sub(1).and_then(|last| app.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry(KEY, last)))) {
        app.focus = i;
    }
}
