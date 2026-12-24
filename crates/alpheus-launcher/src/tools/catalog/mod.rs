//! The Tools menu's catalog: the built-in table, the `Context` that decides which rows show, ready or
//! dim, and the merged categories and entries. Built at each open, dropped at close. Pure: no thread,
//! no command, no log.

pub mod availability;
pub mod blocked;
pub mod builtin;
pub mod category;
pub mod choices;
pub mod clip;
pub mod context;
pub mod entry;
pub mod entry_kind;
pub mod flat;
pub mod item;
pub mod program;

use crate::tools::catalog::availability::{Availability, availability};
use crate::tools::catalog::blocked::Blocked;
use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::table::BUILTINS;
use crate::tools::catalog::category::Category;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::context::Context;
use crate::tools::catalog::entry::Entry;
use crate::tools::catalog::entry_kind::EntryKind;
use crate::tools::catalog::flat::Flat;
use crate::tools::catalog::item::Item;
use crate::tools::diag::scan::{PORTS_PROMPT, Scan, TARGET_PROMPT};
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_config::tools::{
    entry_config::EntryConfig,
    limits::{BUILTIN_CATEGORIES, DEFAULT_ORDER},
    tools_config::ToolsConfig,
};
use std::borrow::Cow;
#[cfg(test)]
mod tests;

/// A category with no glyph of its own.
pub const FOLDER: char = '\u{F024B}';
/// The built-in categories' orders, in `BUILTIN_CATEGORIES`' order.
const BUILTIN_ORDERS: [u16; 7] = [10, 20, 30, 40, 80, 90, 70];
/// Their hues, in the same order.
const BUILTIN_HUES: [Hue; 7] = [Hue::Blue, Hue::Purple, Hue::Cyan, Hue::Orange, Hue::Yellow, Hue::Red, Hue::Green];
/// The hues user categories take in turn, by their place among the user categories.
const USER_HUES: [Hue; 7] = [Hue::Blue, Hue::Cyan, Hue::Green, Hue::Yellow, Hue::Orange, Hue::Red, Hue::Purple];
/// Their glyphs (Nerd Font Material Design), in the same order.
const BUILTIN_GLYPHS: [char; 7] = ['\u{F0493}', '\u{F056E}', '\u{F05B7}', '\u{F0100}', '\u{F08D6}', '\u{F0343}', '\u{F00E4}'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub categories: Vec<Category>,
    /// The built-ins that show (table order), then the user entries (file order).
    pub entries: Vec<Entry>,
    /// The entries `[tools] root` lists at the root, first, in that order.
    pub root: Vec<usize>,
}

/// What `builtin_shape` returns: the fields of an `Entry` a built-in sets beyond its row.
struct Shape {
    choices: Choices,
    confirm: bool,
    ask: Option<String>,
    ask_overrides: Vec<(String, Option<String>)>,
}

impl Shape {
    /// Nothing beyond the row.
    fn plain() -> Shape {
        Shape { choices: Choices::None, confirm: false, ask: None, ask_overrides: Vec::new() }
    }
}

impl Catalog {
    /// The catalog for `t` under `c`. An unknown id in `hide`, `root` or `keys` is noted once per list,
    /// however many it holds (never quoted), and ignored, so a file written for a newer alpheus stays valid.
    pub fn build(t: &ToolsConfig, c: &Context, note: &mut dyn FnMut(&str)) -> Catalog {
        note_unknown_ids(t, note);
        let categories = build_categories(t);
        // An entry of a category cut past the bound never gets here (`config::bounded` drops it).
        let category_of = |name: &str| categories.iter().position(|k| k.name == name);
        let mut entries = Vec::new();
        if t.builtins {
            entries.extend(builtin_entries(t, c, &category_of));
        }
        entries.extend(t.entries.iter().enumerate().map(|(i, e)| user_entry(i, e, &category_of)));
        let root = root_entries(t, &entries);
        let mut catalog = Catalog { categories, entries, root };
        catalog.claim_letters(t);
        catalog
    }

    /// Gives each entry the letter it wants unless an earlier one took it, in display order: the
    /// root's entries (All's Pinned section), then each category's in category order. A user entry wants its `key`,
    /// a built-in its `[tools] keys` letter, else its default.
    fn claim_letters(&mut self, t: &ToolsConfig) {
        let rows = self.root_rows();
        let mut order: Vec<usize> = rows.iter().filter_map(|r| if let Item::Entry(e) = *r { Some(e) } else { None }).collect();
        for r in &rows {
            if let Item::Category(k) = *r {
                order.extend(self.category_rows(k));
            }
        }
        let mut taken: Vec<char> = Vec::new();
        for i in order {
            let Some(e) = self.entries.get_mut(i) else { continue };
            if let Some(l) = wanted_letter(e, t)
                && !taken.contains(&l)
            {
                taken.push(l);
                e.letter = Some(l);
            }
        }
    }

    /// How many entries want a letter an earlier claimant took (the glue logs the count, never
    /// which).
    pub fn lost_letters(&self, t: &ToolsConfig) -> usize {
        self.entries.iter().filter(|e| e.letter.is_none() && wanted_letter(e, t).is_some()).count()
    }

    /// Whether entry `e` is one of the root's (`[tools] root`, or a user entry with no category):
    /// what the panel's Pinned section lists.
    pub fn is_pinned(&self, e: usize) -> bool {
        self.root.contains(&e) || self.entries.get(e).is_some_and(|x| x.category.is_none())
    }

    /// The root's rows: the built-ins `[tools] root` lists, then the categories that hold an
    /// entry and the root user entries sorted together by `order`, then name.
    pub fn root_rows(&self) -> Vec<Item> {
        let mut rows: Vec<Item> = self.root.iter().map(|&e| Item::Entry(e)).collect();
        let mut sorted: Vec<(u16, String, u8, Item)> = Vec::new();
        for (i, k) in self.categories.iter().enumerate() {
            if self.entries.iter().any(|e| e.category == Some(i)) {
                sorted.push((k.order, k.name.to_lowercase(), 0, Item::Category(i)));
            }
        }
        for (i, e) in self.entries.iter().enumerate() {
            if e.category.is_none() {
                sorted.push((e.order, e.name.to_lowercase(), 1, Item::Entry(i)));
            }
        }
        sorted.sort_by(|a, b| (a.0, &a.1, a.2).cmp(&(b.0, &b.1, b.2)));
        rows.extend(sorted.into_iter().map(|s| s.3));
        rows
    }

    /// The entries of category `category`: its built-ins in the table's order, then its user
    /// entries in the file's order.
    pub fn category_rows(&self, category: usize) -> Vec<usize> {
        self.entries.iter().enumerate().filter(|(_, e)| e.category == Some(category)).map(|(i, _)| i).collect()
    }

    /// Every entry, then every fixed choice as (entry, choice); never a dynamic choice.
    pub fn flat(&self) -> Vec<Flat> {
        let mut rows: Vec<Flat> = (0..self.entries.len()).map(|entry| Flat { entry, choice: None }).collect();
        for (entry, e) in self.entries.iter().enumerate() {
            if let Choices::Fixed(list) = &e.choices {
                rows.extend((0..list.len()).map(|choice| Flat { entry, choice: Some(choice) }));
            }
        }
        rows
    }

    /// The history key of a fixed choice of `entry`.
    pub fn choice_key(&self, entry: usize, choice: &str) -> String {
        self.entries.get(entry).map(|e| format!("{}/{choice}", e.key)).unwrap_or_default()
    }
}

/// The choices, confirmation and prompts a built-in entry carries beyond its row: only the
/// diagnostics ones, the shutdown and the wallpaper have any.
fn builtin_shape(action: BuiltinAction, c: &Context) -> Shape {
    let plain = Shape::plain();
    match action {
        BuiltinAction::Scan => Shape {
            choices: Choices::Fixed(Scan::ALL.iter().map(|s| s.label().to_string()).collect()),
            ask: Some(TARGET_PROMPT.to_string()),
            ask_overrides: vec![
                (Scan::HostDiscovery.label().to_string(), None),
                (Scan::Ports.label().to_string(), Some(PORTS_PROMPT.to_string())),
            ],
            ..plain
        },
        // A restart drops the histories: a second Enter, as a Settings restart asks first.
        BuiltinAction::UsbReset | BuiltinAction::Reload => Shape { confirm: true, ..plain },
        BuiltinAction::Shutdown => {
            Shape { choices: Choices::Fixed(alpheus_bar::launch::shutdown::shutdown_labels(c.shutdown_left)), ..plain }
        }
        // The folder is read when its level opens (`nav/mod.rs`'s `Job::Folder`): never in the flat
        // search, never recorded, as a `choices_cmd`.
        BuiltinAction::Wallpaper => Shape { choices: Choices::Command, ..plain },
        _ => plain,
    }
}

fn icon_of(s: &Option<String>) -> Option<char> {
    s.as_deref().and_then(|s| s.chars().next())
}

/// The letter `e` wants: a user entry its `key`, a built-in its `[tools] keys` letter, else its
/// default. A dim row wants none: a key that does nothing is a trap.
fn wanted_letter(e: &Entry, t: &ToolsConfig) -> Option<char> {
    if e.blocked.is_some() {
        return None;
    }
    match e.kind {
        EntryKind::Builtin(b) => BUILTINS.get(b).and_then(|b| t.keys.get(b.id).copied().or(b.key)),
        EntryKind::User(u) => t.entries.get(u).and_then(|u| u.key),
    }
}

/// Notes (once per list, never quoting) the ids of `[tools] hide`, `root` and `keys` no built-in has.
fn note_unknown_ids(t: &ToolsConfig, note: &mut dyn FnMut(&str)) {
    let known = |id: &String| BUILTINS.iter().any(|b| b.id == id);
    if !t.hide.iter().all(known) {
        note("tools: unknown built-in id in [tools] hide");
    }
    if !t.root.iter().all(known) {
        note("tools: unknown built-in id in [tools] root");
    }
    if !t.keys.keys().all(known) {
        note("tools: unknown built-in id in [tools] keys");
    }
}

/// The built-in categories, restyled by the user's of the same name, then the user's own.
fn build_categories(t: &ToolsConfig) -> Vec<Category> {
    let mut categories: Vec<Category> = BUILTIN_CATEGORIES
        .iter()
        .zip(BUILTIN_GLYPHS)
        .zip(BUILTIN_ORDERS)
        .zip(BUILTIN_HUES)
        .map(|(((name, icon), order), hue)| Category { name: (*name).to_string(), icon, order, hue: Some(hue) })
        .collect();
    let mut user_categories = 0;
    for u in &t.categories {
        match categories.iter_mut().find(|k| k.name == u.name) {
            // A user category of a built-in's name restyles it.
            Some(k) => {
                k.icon = icon_of(&u.icon).unwrap_or(k.icon);
                k.order = u.order.unwrap_or(k.order);
            }
            None => {
                categories.push(Category {
                    name: u.name.clone(),
                    icon: icon_of(&u.icon).unwrap_or(FOLDER),
                    order: u.order.unwrap_or(DEFAULT_ORDER),
                    hue: USER_HUES.get(user_categories % USER_HUES.len()).copied(),
                });
                user_categories += 1;
            }
        }
    }
    categories
}

/// The built-in entries `c` shows and `t` does not hide.
fn builtin_entries(t: &ToolsConfig, c: &Context, category_of: &dyn Fn(&str) -> Option<usize>) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, b) in BUILTINS.iter().enumerate() {
        let blocked = match availability(b, c) {
            Availability::Hidden => continue,
            Availability::Shown => None,
            Availability::Dim(why) => Some(why),
        };
        if !t.hide.iter().any(|h| h == b.id) {
            // A dim row runs nothing of its own: no choices, no prompt, no question, no state.
            let Shape { choices, confirm, ask, ask_overrides } = match blocked {
                Some(_) => Shape::plain(),
                None => builtin_shape(b.action, c),
            };
            out.push(Entry {
                kind: EntryKind::Builtin(i),
                name: b.label.to_string(),
                category: category_of(b.category),
                icon: Some(b.glyph),
                order: DEFAULT_ORDER,
                choices,
                confirm,
                ask,
                ask_overrides,
                has_state: blocked.is_none() && matches!(b.action, BuiltinAction::Dnd | BuiltinAction::Toggle(_)),
                key: format!("tool:builtin:{}", b.id),
                letter: None,
                description: Some(blocked.as_ref().map_or(Cow::Borrowed(b.description), Blocked::reason)),
                blocked,
            });
        }
    }
    out
}

/// The entry of `[[tools.entries]]`'s `i`th item.
fn user_entry(i: usize, e: &EntryConfig, category_of: &dyn Fn(&str) -> Option<usize>) -> Entry {
    let choices = if !e.choices.is_empty() {
        Choices::Fixed(e.choices.clone())
    } else if !e.choices_cmd.is_empty() {
        Choices::Command
    } else {
        Choices::None
    };
    Entry {
        kind: EntryKind::User(i),
        name: e.name.clone(),
        category: e.category.as_deref().and_then(category_of),
        icon: icon_of(&e.icon),
        order: e.order.unwrap_or(DEFAULT_ORDER),
        choices,
        confirm: e.confirm,
        ask: e.ask.clone(),
        ask_overrides: Vec::new(),
        has_state: !e.state.is_empty(),
        key: format!("tool:user:{}/{}", e.category.as_deref().unwrap_or(""), e.name),
        letter: None,
        description: e.description.clone().map(Cow::Owned),
        blocked: None,
    }
}

/// The entries `[tools] root` names, in its order, once each.
fn root_entries(t: &ToolsConfig, entries: &[Entry]) -> Vec<usize> {
    let mut root = Vec::new();
    for id in &t.root {
        let at = entries.iter().position(|e| matches!(e.kind, EntryKind::Builtin(b) if BUILTINS.get(b).is_some_and(|b| b.id == id)));
        if let Some(at) = at
            && !root.contains(&at)
        {
            root.push(at);
        }
    }
    root
}
