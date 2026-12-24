//! The lists of the Settings tab: a sub-list of rows under the key's own, saved whole after each
//! change. A list of fixed words (modules, resources, pill kinds) has a row per word with a switch;
//! a free list (fonts, mounts, Wi-Fi names) has a row per string, `Add…` under it, and `Delete`
//! or `x` on an entry. `Shift+↑`/`Shift+↓` moves an entry of an ordered list.
//!
//! The modules' list has two parts: the modules that draw a cell, in the bar's order, then a dim
//! line and the features that draw none (`FEATURES`), which have no place to move.
//!
//! Never:
//! - send more than one change per move, or a move that changes nothing;
//! - move a word that is off, or past the last one that is on (an off word has no place), or a
//!   feature without a cell (it has no order).
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings), docs/keys.md.

use super::rows::list_of;
use super::{edit, night, picker, rules};
use crate::app::center::App;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::state::item::Item;
use alpheus_common::settings::keys::widget::Widget;
use alpheus_common::settings::keys::{Key, key};
use alpheus_common::wire::settings::list;

/// The modules of `bar.toml` that draw no cell: features of the daemon listed with the others.
pub const FEATURES: [&str; 3] = ["osd", "quick", "displays"];

/// The dim line between the cells and the features without one.
const DIVIDER: &str = "features without a cell";

/// One row of a list: its text, and for a fixed list whether the word is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub text: String,
    pub on: bool,
    /// The dim line of the modules' list: not a word, nothing to toggle or move.
    pub divider: bool,
}

impl Entry {
    fn word(text: &str, on: bool) -> Entry {
        Entry { text: text.to_string(), on, divider: false }
    }
}

/// The entries of `key`'s list as `raw` holds them: a fixed list shows the words that are on first,
/// in their order, then the others in the table's; a free list its strings. Other keys have none.
pub fn entries(key: &Key, raw: &str) -> Vec<Entry> {
    match key.widget {
        Widget::Words { all, .. } if key.path == "modules" => {
            let on = on_words(all, raw);
            let (features, cells): (Vec<&str>, Vec<&str>) = all.iter().partition(|w| FEATURES.contains(w));
            let mut v = word_entries(&cells, &on);
            v.push(Entry { text: DIVIDER.into(), on: false, divider: true });
            v.extend(word_entries(&features, &on));
            v
        }
        Widget::Words { all, .. } => word_entries(all, &on_words(all, raw)),
        Widget::Strings { .. } => list_of(raw).into_iter().map(|text| Entry { text, on: true, divider: false }).collect(),
        Widget::Rules => rules::texts(raw).into_iter().map(|text| Entry { text, on: true, divider: false }).collect(),
        Widget::NightLight => night::entries(raw),
        _ => Vec::new(),
    }
}

/// The words of `all` that are on, in `on`'s order, then the others in the table's.
fn word_entries(all: &[&str], on: &[String]) -> Vec<Entry> {
    let on_here = on.iter().filter(|w| all.contains(&w.as_str()));
    let off = all.iter().filter(|w| !on.iter().any(|o| o == *w));
    on_here.map(|w| Entry::word(w, true)).chain(off.map(|w| Entry::word(w, false))).collect()
}

/// The words of `raw` that the table offers, each once.
fn on_words(all: &[&str], raw: &str) -> Vec<String> {
    let mut on: Vec<String> = Vec::new();
    for w in list_of(raw) {
        if all.contains(&w.as_str()) && !on.contains(&w) {
            on.push(w);
        }
    }
    on
}

/// `items` with the one at `at` moved one place up or down, and where it went; None at an end.
pub fn moved(items: &[String], at: usize, up: bool) -> Option<(Vec<String>, usize)> {
    let to = if up { at.checked_sub(1)? } else { at + 1 };
    if at >= items.len() || to >= items.len() {
        return None;
    }
    let mut v = items.to_vec();
    v.swap(at, to);
    Some((v, to))
}

/// The one-line TOML of the words that are on, in order; a word the table does not offer is left out.
pub fn words_value(all: &[&str], on: &[String]) -> String {
    let kept: Vec<String> = on.iter().filter(|w| all.contains(&w.as_str())).cloned().collect();
    list(&kept)
}

/// The list in `raw` with its `i`th string replaced.
pub fn replaced(raw: &str, i: usize, text: String) -> String {
    let mut items = list_of(raw);
    if let Some(slot) = items.get_mut(i) {
        *slot = text;
    }
    list(&items)
}

/// The list in `raw` with `text` added at its end.
pub fn appended(raw: &str, text: String) -> String {
    let mut items = list_of(raw);
    items.push(text);
    list(&items)
}

/// Enter on an entry: a word toggles, a string opens in the text box.
pub(super) fn activate_entry(app: &mut App, path: &str, at: usize) {
    let Some(k) = key(path) else { return };
    let raw = app.settings.raw(path).unwrap_or("").to_string();
    let Some(entry) = entries(k, &raw).get(at).cloned().filter(|e| !e.divider) else { return };
    match k.widget {
        Widget::Words { all, .. } => {
            let mut on = on_words(all, &raw);
            match on.iter().position(|w| *w == entry.text) {
                Some(i) => {
                    on.remove(i);
                }
                None => on.push(entry.text),
            }
            app.settings_send(k, words_value(all, &on));
        }
        Widget::Rules => rules::activate(app, at),
        Widget::NightLight => night_entry(app, k, &raw, at),
        _ => edit::open_entry(app, k, at, entry.text),
    }
}

/// Enter on a field of the night light's group: the mode moves on, any other opens the text box.
fn night_entry(app: &mut App, k: &'static Key, raw: &str, at: usize) {
    match night::fields(raw).get(at) {
        Some(night::Field::Mode) => {
            if let Some(value) = night::next_mode(raw, 1) {
                app.settings_send(k, value);
            }
        }
        Some(&field) => edit::open_night(app, k, field, night::text_of(raw, field)),
        None => {}
    }
}

/// ←/→ on an entry: a field of the night light's group steps. False for the entries that do not
/// use the arrows.
pub(super) fn adjust_entry(app: &mut App, path: &str, at: usize, dir: i8) -> bool {
    let Some(k) = key(path).filter(|k| matches!(k.widget, Widget::NightLight)) else { return false };
    let raw = app.settings.raw(path).unwrap_or("").to_string();
    if let Some(value) = night::adjust(&raw, at, dir) {
        app.settings_send(k, value);
    }
    true
}

/// Enter on `Add…`: the box opens empty, unless the list is full.
pub(super) fn open_add(app: &mut App, path: &str) {
    let Some(k) = key(path) else { return };
    if matches!(k.widget, Widget::Rules) {
        return picker::open(app);
    }
    let Widget::Strings { max_items, .. } = k.widget else { return };
    if list_of(app.settings.raw(path).unwrap_or("")).len() < max_items {
        edit::open_new(app, k);
    }
}

/// `Shift+↑` / `Shift+↓`: the focused entry of an ordered list goes one place; the list is saved
/// whole, once, and the cursor follows the entry.
pub(super) fn move_focused(app: &mut App, up: bool) {
    let Some(Item::Setting(SettingItem::Entry(path, at))) = app.focused() else { return };
    let Some(k) = key(path) else { return };
    let raw = app.settings.raw(path).unwrap_or("").to_string();
    let (value, to) = match k.widget {
        Widget::Rules => return rules::move_rule(app, at, up),
        Widget::Words { all, ordered: true } => {
            // The features without a cell keep their words and never move.
            let (features, cells): (Vec<String>, Vec<String>) =
                on_words(all, &raw).into_iter().partition(|w| k.path == "modules" && FEATURES.contains(&w.as_str()));
            let Some((mut v, to)) = moved(&cells, at, up) else { return };
            v.extend(features);
            (words_value(all, &v), to)
        }
        Widget::Strings { ordered: true, .. } => {
            let Some((v, to)) = moved(&list_of(&raw), at, up) else { return };
            (list(&v), to)
        }
        _ => return,
    };
    app.settings_send(k, value);
    app.focus = (app.focus + to).saturating_sub(at);
}

/// `Delete` or `x` on an entry of a free list; true when it was one.
pub(super) fn delete_focused(app: &mut App) -> bool {
    let Some(Item::Setting(SettingItem::Entry(path, at))) = app.focused() else { return false };
    if path == rules::KEY {
        return rules::delete(app, at);
    }
    let Some(k) = key(path).filter(|k| matches!(k.widget, Widget::Strings { .. })) else { return false };
    let mut items = list_of(app.settings.raw(path).unwrap_or(""));
    if at >= items.len() {
        return false;
    }
    items.remove(at);
    app.settings_send(k, list(&items));
    app.clamp_focus();
    true
}
