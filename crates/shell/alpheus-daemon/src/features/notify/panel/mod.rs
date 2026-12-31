//! The notification panel: what it shows, how its selection moves, and what a key or a press on it
//! asks for. Supports live filtering over the history and an inline named-action picker (`→`) for
//! live entries that offer non-default actions.
//!
//! Never:
//! - talk to a bus, start a thread or run a command;
//! - log the filter text or any entry text;
//! - panic (clippy denies it, see `lib.rs`).
//!
//! See: docs/features/notifications.md.

pub(super) mod chosen;
pub(super) mod item;
pub(super) mod panel_action;

use crate::features::notify::bubbles::clock;
use crate::features::notify::panel::chosen::Chosen;
use crate::features::notify::panel::item::Item;
use crate::features::notify::panel::panel_action::PanelAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::widgets::boxed::{self, Boxed};
use alpheus_bar::widgets::list;
use alpheus_bar::widgets::row::{self, Row};
use alpheus_notify::notify::{activation::DEFAULT_ACTION, center::Center, entry::Entry};
use alpheus_sources::session::players::Players;
use alpheus_status::media::{MediaAction, MediaPopup};
use alpheus_surface::keys::key::Key;
use alpheus_vocab::notify::action::Action;
use std::time::Instant;

/// Content width in cells: the media card's, since `alpheus_status::media::popup::press` hit-tests its buttons at it.
pub const WIDTH: u16 = alpheus_status::media::popup::WIDTH;
/// Rows outside the history and the card: a separator, "Do not disturb", "Clear all", the keys.
const FOOTER: usize = 4;
/// Maximum characters kept in the live filter string.
const MAX_FILTER_CHARS: usize = 64;
/// The last row, muted, never selected: what the panel's keys do.
const KEYS: &str = "⏎ run · del remove · esc close";
/// Keys hint when the selected entry offers named actions.
const KEYS_WITH_ACTIONS: &str = "⏎ run · → actions · esc close";
/// Keys hint while a live filter is active.
const KEYS_FILTER: &str = "⏎ run · esc clear filter";
/// Keys hint inside the inline named-action picker.
const KEYS_ACTIONS: &str = "⏎ run · ← back · esc back";

/// Inline named-action picker opened on a live notification entry (`→`, or `Enter` when the entry
/// has named actions and no `default` action).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ActionsView {
    id: u32,
    selected: usize,
}

/// One row of the panel as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The card's n-th row.
    Card(usize),
    CardSeparator,
    /// The active live filter query bar.
    Filter,
    /// An entry's first (false) or second (true) line (index in `Center::history()`).
    Entry(usize, bool),
    Empty,
    NoMatch,
    Separator,
    Dnd,
    Clear,
    Keys,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    /// Index in the active items list, found again from `chosen` before each use.
    pub selected: usize,
    /// What `selected` points at, kept across changes to the history.
    pub chosen: Option<Chosen>,
    /// The first shown history entry index (inside the filtered list).
    pub top: usize,
    /// The card's own selection (its buttons, its players).
    pub media: MediaPopup,
    /// Rows the popup may take under its bar: the history scrolls past it.
    pub room: u16,
    /// The history length last shown (the wiring logs a change).
    pub entries: usize,
    /// The media card heads the list (the log says so once it is shown).
    card: bool,
    /// Case-insensitive live filter over app, summary and body (empty = all history).
    filter: String,
    /// Inline named-action picker when open on a live entry.
    actions: Option<ActionsView>,
}

/// The card's rows: the media popup's lines, none without a shown player.
fn card_rows(players: Option<&Players>) -> usize {
    match players {
        Some(p) => alpheus_status::media::popup::lines(p).len(),
        None => 0,
    }
}

/// Labelled actions a live entry exposes in the inline picker.
fn labelled_actions(e: &Entry) -> Vec<&Action> {
    if !e.live {
        return Vec::new();
    }
    e.actions.iter().filter(|a| !a.label.trim().is_empty()).collect()
}

/// Whether `e` is live and offers at least one named (non-`default`) action with a label.
fn has_named_actions(e: &Entry) -> bool {
    e.live && e.actions.iter().any(|a| a.key != DEFAULT_ACTION && !a.label.trim().is_empty())
}

/// Whether `e` matches the lowercased filter substring across app, summary or body.
fn matches_filter(e: &Entry, needle_lower: &str) -> bool {
    e.app.to_lowercase().contains(needle_lower)
        || e.summary.to_lowercase().contains(needle_lower)
        || e.body.to_lowercase().contains(needle_lower)
}

/// Indices in `center.history()` matching `filter` (all entries when `filter` is empty).
fn matching_indices(center: &Center, filter: &str) -> Vec<usize> {
    if filter.is_empty() {
        return (0..center.history().count()).collect();
    }
    let needle = filter.to_lowercase();
    center.history().enumerate().filter(|(_, e)| matches_filter(e, &needle)).map(|(i, _)| i).collect()
}

/// What can be selected, top to bottom: the card when it shows, every entry, then the footer's two.
pub fn items(center: &Center, players: Option<&Players>) -> Vec<Item> {
    panel_items(center, players, "")
}

/// Like `items`, restricted to entries matching `filter`.
fn panel_items(center: &Center, players: Option<&Players>, filter: &str) -> Vec<Item> {
    let mut v = Vec::new();
    if card_rows(players) > 0 {
        v.push(Item::Card);
    }
    v.extend(matching_indices(center, filter).into_iter().map(Item::Entry));
    v.extend([Item::Dnd, Item::Clear]);
    v
}

/// Entries shown at once in `room` rows: what the card, optional filter bar and footer leave, two
/// rows each; one at least.
fn visible(card: usize, room: u16, has_filter: bool) -> usize {
    let fixed = card + usize::from(card > 0) + usize::from(has_filter) + FOOTER;
    (usize::from(room).saturating_sub(fixed) / 2).max(1)
}

/// The panel's rows top to bottom as `Line`s: the card, its separator, optional filter bar, the
/// window over the matching history (two lines an entry, or `Empty`/`NoMatch`), then the footer.
fn layout(center: &Center, players: Option<&Players>, p: &Panel) -> Vec<Line> {
    let card = card_rows(players);
    let mut v: Vec<Line> = (0..card).map(Line::Card).collect();
    if card > 0 {
        v.push(Line::CardSeparator);
    }
    let has_filter = !p.filter.is_empty();
    if has_filter {
        v.push(Line::Filter);
    }
    let matched = matching_indices(center, &p.filter);
    let len = matched.len();
    if len == 0 {
        v.push(if has_filter { Line::NoMatch } else { Line::Empty });
    } else {
        let shown = visible(card, p.room, has_filter);
        let top = p.top.min(len.saturating_sub(shown));
        for &hist_idx in &matched[top..len.min(top + shown)] {
            v.push(Line::Entry(hist_idx, false));
            v.push(Line::Entry(hist_idx, true));
        }
    }
    v.extend([Line::Separator, Line::Dnd, Line::Clear, Line::Keys]);
    v
}

impl Panel {
    /// Whether the media card heads the list, as the toggle found it.
    pub(crate) fn card(&self) -> bool {
        self.card
    }

    pub(crate) fn set_card(&mut self, card: bool) {
        self.card = card;
    }

    /// Active live filter query (empty when unfiltered).
    #[cfg(test)]
    pub(crate) fn filter(&self) -> &str {
        &self.filter
    }

    /// Whether the inline named-action picker is currently open.
    #[cfg(test)]
    pub(crate) fn in_actions(&self) -> bool {
        self.actions.is_some()
    }

    /// At open: the newest entry selected, else the card, else "Do not disturb".
    pub fn new(center: &Center, players: Option<&Players>, room: u16) -> Panel {
        let items = items(center, players);
        let first_entry = items.iter().position(|i| matches!(i, Item::Entry(_)));
        let card = items.iter().position(|i| *i == Item::Card);
        let selected = match (first_entry, card) {
            (Some(i), _) | (None, Some(i)) => i,
            (None, None) => 0,
        };
        // Without a player the card's own selection points at no row (`usize::MAX`).
        let media = match players {
            Some(pl) => MediaPopup::new(pl),
            None => MediaPopup { selected: usize::MAX, button: 1, chosen: None },
        };
        let mut p = Panel {
            selected,
            chosen: None,
            top: 0,
            media,
            room,
            entries: center.history().count(),
            card: false,
            filter: String::new(),
            actions: None,
        };
        p.remember(center, &items);
        p
    }

    /// `chosen` from `selected` (after a fit, a key, a press).
    fn remember(&mut self, center: &Center, items: &[Item]) {
        self.chosen = match items.get(self.selected) {
            Some(Item::Card) => Some(Chosen::Card),
            Some(Item::Entry(i)) => center.history().nth(*i).map(|e| Chosen::Entry(e.id)),
            Some(Item::Dnd) => Some(Chosen::Dnd),
            Some(Item::Clear) => Some(Chosen::Clear),
            None => None,
        };
    }

    /// Drops `actions` if its notification went away, expired or no longer has actions; otherwise
    /// clamps its selected action index.
    fn fit_actions(&mut self, center: &Center) {
        let Some(view) = self.actions.as_mut() else { return };
        let count = center.history().find(|e| e.id == view.id).map_or(0, |e| labelled_actions(e).len());
        if count == 0 {
            self.actions = None;
        } else {
            view.selected = view.selected.min(count - 1);
        }
    }

    /// The selection on `chosen`'s row where it now is; gone, on the row it had (clamped), and
    /// that row remembered anew.
    fn fit(&mut self, center: &Center, items: &[Item]) {
        self.fit_actions(center);
        let found = match self.chosen {
            Some(Chosen::Card) => items.iter().position(|i| *i == Item::Card),
            Some(Chosen::Entry(id)) => match center.history().position(|e| e.id == id) {
                Some(n) => items.iter().position(|i| *i == Item::Entry(n)),
                None => None,
            },
            Some(Chosen::Dnd) => items.iter().position(|i| *i == Item::Dnd),
            Some(Chosen::Clear) => items.iter().position(|i| *i == Item::Clear),
            None => None,
        };
        if let Some(i) = found {
            self.selected = i;
        } else {
            self.selected = match self.chosen {
                Some(Chosen::Entry(_)) => neighbour(items, self.selected),
                _ => self.selected.min(items.len().saturating_sub(1)),
            };
            self.remember(center, items);
        }
    }
}

/// Where the selection goes when its entry, at `row` of `items` before it went, is gone: the entry
/// above it, else the one that took its row; with no entry left, the first row after them
/// ("Do not disturb").
fn neighbour(items: &[Item], row: usize) -> usize {
    let entries: Vec<usize> = items.iter().enumerate().filter(|(_, i)| matches!(i, Item::Entry(_))).map(|(r, _)| r).collect();
    match (entries.first(), entries.last()) {
        (Some(&first), Some(&last)) => row.saturating_sub(1).clamp(first, last),
        _ => items.iter().position(|i| *i == Item::Dnd).unwrap_or(0),
    }
}

/// Before drawing: the selection found again on what it chose (an arrival above an entry moves
/// its row, not the selection), the card's own selection re-fitted (a player gone, a capability
/// lost), the window over the history following the selected entry.
pub fn scroll_into_view(p: &mut Panel, center: &Center, players: Option<&Players>) {
    let items = panel_items(center, players, &p.filter);
    p.fit(center, &items);
    if let Some(pl) = players {
        p.media.fit(pl);
    }
    let matched = matching_indices(center, &p.filter);
    let shown = visible(card_rows(players), p.room, !p.filter.is_empty());
    let at = match items.get(p.selected) {
        Some(Item::Entry(hist_idx)) => matched.iter().position(|&m| m == *hist_idx).unwrap_or(p.top),
        _ => p.top,
    };
    p.top = list::keep_visible(at, p.top, shown, matched.len());
}

/// The panel's cells: `WIDTH` wide plus the pad cells, the separator rows recorded for the painter.
/// `now` times the media card; `today` (local minutes since 1970) the entries: "14:02" or "Oct 8".
pub fn rows(center: &Center, players: Option<&Players>, p: &Panel, now: Instant, today: u32) -> Boxed {
    if let Some(ref view) = p.actions
        && let Some(entry) = center.history().find(|e| e.id == view.id)
    {
        let actions = labelled_actions(entry);
        if !actions.is_empty() {
            return rows_actions(entry, &actions, view.selected);
        }
    }
    let items = panel_items(center, players, &p.filter);
    let selected = items.get(p.selected).copied();
    let history: Vec<&Entry> = center.history().collect();
    let total_entries = history.len();
    let matched_count = if p.filter.is_empty() { total_entries } else { matching_indices(center, &p.filter).len() };
    let card = match players {
        Some(pl) if card_rows(players) > 0 => {
            // The card's band only while the card holds the selection: otherwise its own selection
            // is moved off every row (`usize::MAX`), and the rest of `p.media` is kept.
            let focus = if selected == Some(Item::Card) { p.media.clone() } else { MediaPopup { selected: usize::MAX, ..p.media.clone() } };
            alpheus_status::media::popup::rows(pl, &focus, now, WIDTH)
        }
        _ => Boxed::default(),
    };
    let columns = WIDTH + 2;
    // The card comes first: its own separators keep their row numbers.
    let mut out = Boxed {
        rows: Vec::new(),
        separators: card.separators.clone(),
        divider: None,
        graphs: Vec::new(),
        shapes: Vec::new(),
        edge: boxed::Edge::Text,
        overlay: Vec::new(),
    };
    let selected_has_named = matches!(selected, Some(Item::Entry(i)) if history.get(i).is_some_and(|e| has_named_actions(e)));
    let keys_text = if !p.filter.is_empty() {
        KEYS_FILTER
    } else if selected_has_named {
        KEYS_WITH_ACTIONS
    } else {
        KEYS
    };
    for (r, line) in layout(center, players, p).into_iter().enumerate() {
        let mut g = Grid::empty(columns);
        match line {
            Line::Card(i) => {
                if let Some(c) = card.rows.get(i) {
                    g = c.clone();
                }
            }
            Line::CardSeparator | Line::Separator => out.separators.push(r),
            Line::Filter => {
                let count = format!("{matched_count}/{total_entries}");
                row::row(
                    &mut g,
                    0,
                    columns,
                    &Row {
                        icon: Some('/'),
                        icon_style: Style::ACCENT,
                        text: &p.filter,
                        right: &count,
                        style: Style::NORMAL,
                        selected: false,
                    },
                );
            }
            Line::Entry(i, second) => {
                if let Some(e) = history.get(i) {
                    entry_row(&mut g, e, second, selected == Some(Item::Entry(i)), today);
                }
            }
            Line::Empty => plain(&mut g, "No notifications", "", Style::MUTED, false),
            Line::NoMatch => plain(&mut g, "No matching notifications", "", Style::MUTED, false),
            Line::Dnd => plain(&mut g, "Do not disturb", if center.dnd() { "●" } else { "○" }, Style::NORMAL, selected == Some(Item::Dnd)),
            Line::Clear => plain(&mut g, "Clear all", "", Style::NORMAL, selected == Some(Item::Clear)),
            Line::Keys => plain(&mut g, keys_text, "", Style::MUTED, false),
        }
        out.rows.push(g);
    }
    out
}

/// Inline named-action picker layout: header `‹ <app>`, separator, summary line, each labelled
/// action row, separator, keys hint.
fn rows_actions(entry: &Entry, actions: &[&Action], selected: usize) -> Boxed {
    let columns = WIDTH + 2;
    let mut rows = Vec::with_capacity(actions.len() + 5);
    let mut head = Grid::empty(columns);
    row::row(
        &mut head,
        0,
        columns,
        &Row { icon: Some('‹'), icon_style: Style::MUTED, text: &entry.app, right: "", style: Style::MUTED, selected: false },
    );
    rows.push(head);
    rows.push(Grid::empty(columns)); // separator at row 1

    let summary_text = entry_second_line(entry);
    let mut summary = Grid::empty(columns);
    plain(&mut summary, summary_text, "", Style::MUTED, false);
    rows.push(summary);

    let sel = selected.min(actions.len().saturating_sub(1));
    for (idx, act) in actions.iter().enumerate() {
        let mut g = Grid::empty(columns);
        plain(&mut g, &act.label, "", Style::NORMAL, idx == sel);
        rows.push(g);
    }
    let footer_sep = rows.len();
    rows.push(Grid::empty(columns));
    let mut keys = Grid::empty(columns);
    plain(&mut keys, KEYS_ACTIONS, "", Style::MUTED, false);
    rows.push(keys);

    Boxed {
        rows,
        separators: vec![1, footer_sep],
        divider: None,
        graphs: Vec::new(),
        shapes: Vec::new(),
        edge: boxed::Edge::Text,
        overlay: Vec::new(),
    }
}

/// A row of text from the first content cell, `right` right-aligned, as a menu row draws it.
fn plain(g: &mut Grid, text: &str, right: &str, style: Style, selected: bool) {
    let end = g.width();
    row::row(g, 0, end, &Row { icon: None, icon_style: style, text, right, style, selected });
}

/// Summary line of an entry, falling back to its first non-blank body line.
fn entry_second_line(e: &Entry) -> &str {
    if e.summary.is_empty() { e.body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default() } else { &e.summary }
}

/// An entry: the glyph, the app and the time, then the summary under the app (with `›` when it
/// offers named actions).
fn entry_row(g: &mut Grid, e: &Entry, second: bool, selected: bool, today: u32) {
    let end = g.width();
    if second {
        let text = format!("  {}", entry_second_line(e));
        let right = if has_named_actions(e) { "›" } else { "" };
        row::row(g, 0, end, &Row { icon: None, icon_style: Style::NORMAL, text: &text, right, style: Style::NORMAL, selected });
    } else {
        let time = clock(e.at, today);
        row::row(
            g,
            0,
            end,
            &Row { icon: Some(e.glyph), icon_style: Style::ACCENT, text: &e.app, right: &time, style: Style::NORMAL, selected },
        );
    }
}

/// What Enter (or a left click) does on `item`: invokes `default` when offered, else opens the
/// inline action picker when the live entry offers named actions.
fn activate(p: &mut Panel, item: Item, center: &Center) -> PanelAction {
    match item {
        Item::Entry(i) => match center.history().nth(i) {
            Some(e) if e.live && e.actions.iter().any(|a| a.key == DEFAULT_ACTION) => {
                PanelAction::Invoke(e.id, e.revision, DEFAULT_ACTION.to_string())
            }
            Some(e) if has_named_actions(e) => {
                p.actions = Some(ActionsView { id: e.id, selected: 0 });
                PanelAction::Redraw
            }
            _ => PanelAction::Nothing,
        },
        Item::Dnd => PanelAction::ToggleDnd,
        Item::Clear => PanelAction::Clear,
        Item::Card => PanelAction::Nothing,
    }
}

/// Opens the inline named-action picker for `item` (`→`), if it is a live entry with named actions.
fn open_actions(p: &mut Panel, item: Item, center: &Center) -> PanelAction {
    let Item::Entry(i) = item else { return PanelAction::Nothing };
    let Some(e) = center.history().nth(i) else { return PanelAction::Nothing };
    if !has_named_actions(e) {
        return PanelAction::Nothing;
    }
    p.actions = Some(ActionsView { id: e.id, selected: 0 });
    PanelAction::Redraw
}

/// ↑ ↓ (Ctrl+P, Ctrl+N), Home and End move, clamped; on the card, ↑ ↓ ← → and Enter are the media
/// popup's (↓ past its last row goes on to the history). Enter activates, → opens a live entry's
/// named actions, Delete removes an entry, typing filters the history, Backspace/Ctrl+U edit the
/// filter, Escape leaves actions, clears the filter or closes.
pub fn key(p: &mut Panel, center: &Center, players: Option<&Players>, k: Key) -> PanelAction {
    p.fit_actions(center);
    if p.actions.is_some() {
        return key_in_actions(p, center, k);
    }
    if k == Key::Escape {
        if !p.filter.is_empty() {
            p.filter.clear();
            p.top = 0;
            let items = panel_items(center, players, &p.filter);
            p.fit(center, &items);
            return PanelAction::Redraw;
        }
        return PanelAction::Close;
    }
    let items = panel_items(center, players, &p.filter);
    p.fit(center, &items);
    let action = key_on(p, center, players, &items, k);
    let refreshed = panel_items(center, players, &p.filter);
    p.remember(center, &refreshed);
    action
}

fn key_in_actions(p: &mut Panel, center: &Center, k: Key) -> PanelAction {
    let Some(view) = p.actions.as_mut() else { return PanelAction::Nothing };
    let Some(entry) = center.history().find(|e| e.id == view.id) else {
        p.actions = None;
        return PanelAction::Redraw;
    };
    let actions = labelled_actions(entry);
    if actions.is_empty() {
        p.actions = None;
        return PanelAction::Redraw;
    }
    let last = actions.len().saturating_sub(1);
    let before = view.selected;
    match k {
        Key::Escape | Key::Left => {
            p.actions = None;
            return PanelAction::Redraw;
        }
        Key::Up | Key::CtrlP => view.selected = view.selected.saturating_sub(1),
        Key::Down | Key::CtrlN => view.selected = (view.selected + 1).min(last),
        Key::Home => view.selected = 0,
        Key::End => view.selected = last,
        Key::Enter | Key::Char(' ') => {
            let act_key = actions[view.selected.min(last)].key.clone();
            let (id, rev) = (entry.id, entry.revision);
            p.actions = None;
            return PanelAction::Invoke(id, rev, act_key);
        }
        _ => return PanelAction::Nothing,
    }
    if view.selected == before { PanelAction::Nothing } else { PanelAction::Redraw }
}

/// The wheel: `steps` notches (negative up), at most 10, each a row as ↑ ↓ moves; one action for
/// them all, so the wiring repaints once. Redraw when any notch moved.
pub fn scroll(p: &mut Panel, center: &Center, players: Option<&Players>, steps: i32) -> PanelAction {
    let k = if steps < 0 { Key::Up } else { Key::Down };
    let mut moved = false;
    for _ in 0..steps.unsigned_abs().min(10) {
        // `|=` sets `moved` once any notch moved the selection, and keeps it set.
        moved |= key(p, center, players, k) != PanelAction::Nothing;
    }
    if moved { PanelAction::Redraw } else { PanelAction::Nothing }
}

/// Applies a filter edit and moves the selection onto the first matching entry when the previous
/// selection is no longer a matching entry.
fn after_filter_change(p: &mut Panel, center: &Center, players: Option<&Players>) -> PanelAction {
    p.top = 0;
    let items = panel_items(center, players, &p.filter);
    if !p.filter.is_empty()
        && let Some(first) = items.iter().position(|i| matches!(i, Item::Entry(_)))
    {
        let kept_entry = matches!(p.chosen, Some(Chosen::Entry(id)) if items.iter().any(|it| matches!(it, Item::Entry(idx) if center.history().nth(*idx).is_some_and(|e| e.id == id))));
        if !kept_entry {
            p.selected = first;
            p.remember(center, &items);
            return PanelAction::Redraw;
        }
    }
    p.fit(center, &items);
    PanelAction::Redraw
}

/// `key` on the selection fitted, before it is remembered.
fn key_on(p: &mut Panel, center: &Center, players: Option<&Players>, items: &[Item], k: Key) -> PanelAction {
    let last = items.len().saturating_sub(1);
    if let (Some(Item::Card), Some(pl)) = (items.get(p.selected), players)
        && matches!(k, Key::Up | Key::Down | Key::CtrlP | Key::CtrlN | Key::Left | Key::Right | Key::Enter)
    {
        let a = alpheus_status::media::popup::key(&mut p.media, pl, k);
        if a != MediaAction::Nothing {
            return PanelAction::Media(a);
        }
        if matches!(k, Key::Down | Key::CtrlN) && p.selected < last {
            p.selected += 1;
            return PanelAction::Redraw;
        }
        return PanelAction::Nothing;
    }
    let before = p.selected;
    match k {
        Key::Up | Key::CtrlP => p.selected = p.selected.saturating_sub(1),
        Key::Down | Key::CtrlN => p.selected = (p.selected + 1).min(last),
        Key::Home => p.selected = 0,
        Key::End => p.selected = last,
        Key::Enter => return items.get(p.selected).map_or(PanelAction::Nothing, |i| activate(p, *i, center)),
        Key::Right => return items.get(p.selected).map_or(PanelAction::Nothing, |i| open_actions(p, *i, center)),
        Key::Delete => {
            return match items.get(p.selected) {
                Some(Item::Entry(i)) => center.history().nth(*i).map_or(PanelAction::Nothing, |e| PanelAction::Remove(e.id)),
                _ => PanelAction::Nothing,
            };
        }
        Key::Backspace => {
            if p.filter.pop().is_some() {
                return after_filter_change(p, center, players);
            }
            return PanelAction::Nothing;
        }
        Key::CtrlU => {
            if !p.filter.is_empty() {
                p.filter.clear();
                return after_filter_change(p, center, players);
            }
            return PanelAction::Nothing;
        }
        Key::Char(' ') if p.filter.is_empty() => {
            return items.get(p.selected).map_or(PanelAction::Nothing, |i| activate(p, *i, center));
        }
        Key::Char(c) if !c.is_control() && p.filter.chars().count() < MAX_FILTER_CHARS => {
            p.filter.push(c);
            return after_filter_change(p, center, players);
        }
        _ => {}
    }
    if p.selected == before { PanelAction::Nothing } else { PanelAction::Redraw }
}

/// Puts the selection on `item` and remembers it; false when `item` is not among `items`, or when
/// the selection was already there.
fn select(p: &mut Panel, center: &Center, items: &[Item], item: Item) -> bool {
    let Some(i) = items.iter().position(|x| *x == item) else { return false };
    let moved = p.selected != i;
    p.selected = i;
    p.remember(center, items);
    moved
}

/// A press at `cell` (Boxed coordinates: column 0 is the pad). Inside the named-action picker,
/// row 0 goes back and an action row invokes it. Otherwise: on the card a left press is the media
/// popup's; on an entry a left press selects it and acts like Enter, a right press removes it; on
/// the footer a left press acts like Enter. The press selects what it ran.
pub fn press(p: &mut Panel, center: &Center, players: Option<&Players>, cell: (u16, u16), button: Button) -> PanelAction {
    p.fit_actions(center);
    if let Some(ref view) = p.actions {
        if button != Button::Left {
            return PanelAction::Nothing;
        }
        if cell.1 == 0 {
            p.actions = None;
            return PanelAction::Redraw;
        }
        let Some(entry) = center.history().find(|e| e.id == view.id) else {
            p.actions = None;
            return PanelAction::Redraw;
        };
        let actions = labelled_actions(entry);
        if let Some(idx) = usize::from(cell.1).checked_sub(3)
            && let Some(act) = actions.get(idx)
        {
            let (id, rev, key) = (entry.id, entry.revision, act.key.clone());
            p.actions = None;
            return PanelAction::Invoke(id, rev, key);
        }
        return PanelAction::Nothing;
    }
    let items = panel_items(center, players, &p.filter);
    p.fit(center, &items);
    let line = layout(center, players, p).get(usize::from(cell.1)).copied();
    match (line, button) {
        (Some(Line::Card(_)), Button::Left) => {
            let Some(pl) = players else { return PanelAction::Nothing };
            match alpheus_status::media::popup::press(&mut p.media, pl, cell, WIDTH) {
                MediaAction::Nothing => PanelAction::Nothing,
                a => {
                    select(p, center, &items, Item::Card);
                    PanelAction::Media(a)
                }
            }
        }
        (Some(Line::Entry(i, _)), Button::Right) => center.history().nth(i).map_or(PanelAction::Nothing, |e| PanelAction::Remove(e.id)),
        (Some(Line::Entry(i, _)), Button::Left) => {
            let moved = select(p, center, &items, Item::Entry(i));
            match activate(p, Item::Entry(i), center) {
                PanelAction::Nothing if moved => PanelAction::Redraw,
                a => a,
            }
        }
        (Some(Line::Dnd), Button::Left) => {
            select(p, center, &items, Item::Dnd);
            PanelAction::ToggleDnd
        }
        (Some(Line::Clear), Button::Left) => {
            select(p, center, &items, Item::Clear);
            PanelAction::Clear
        }
        _ => PanelAction::Nothing,
    }
}

/// The pointer at `cell`: the card, entry, action or footer row under it is selected, nothing runs.
/// On the card the media popup's own hover picks the button. Redraw when anything moved.
pub fn hover(p: &mut Panel, center: &Center, players: Option<&Players>, cell: (u16, u16)) -> PanelAction {
    p.fit_actions(center);
    if let Some(ref mut view) = p.actions {
        let count = center.history().find(|e| e.id == view.id).map_or(0, |e| labelled_actions(e).len());
        if let Some(idx) = usize::from(cell.1).checked_sub(3)
            && idx < count
            && view.selected != idx
        {
            view.selected = idx;
            return PanelAction::Redraw;
        }
        return PanelAction::Nothing;
    }
    let items = panel_items(center, players, &p.filter);
    p.fit(center, &items);
    let line = layout(center, players, p).get(usize::from(cell.1)).copied();
    let moved = match (line, players) {
        (Some(Line::Card(_)), Some(pl)) => {
            let buttons = alpheus_status::media::popup::hover(&mut p.media, pl, cell, WIDTH) != MediaAction::Nothing;
            select(p, center, &items, Item::Card) || buttons
        }
        (Some(Line::Entry(i, _)), _) => select(p, center, &items, Item::Entry(i)),
        (Some(Line::Dnd), _) => select(p, center, &items, Item::Dnd),
        (Some(Line::Clear), _) => select(p, center, &items, Item::Clear),
        _ => false,
    };
    if moved { PanelAction::Redraw } else { PanelAction::Nothing }
}

#[cfg(test)]
mod tests;
