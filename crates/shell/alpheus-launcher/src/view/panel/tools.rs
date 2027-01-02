//! The Super+X menu read as a `Sheet`.
//!
//! It has its tabs, the open tab's rows or the search's results
//! under their category's label, the selected tool's card and the footer that goes with them.
//!
//! See: docs/features/tools-menu.md ("The command panel").

use super::{BoxLayout, draw_label, geometry};
use crate::matching::source::Source;
use crate::state::launcher::Launcher;
use crate::state::origin::Origin;
use crate::tools::catalog::FOLDER;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::entry::Entry;
use crate::tools::catalog::entry_kind::EntryKind;
use crate::tools::nav::ToolsState;
use crate::tools::nav::level::Level;
use crate::tools::nav::row_id::RowId;
use crate::tools::panel::Panel;
use crate::tools::panel::action::{Action, actions};
use crate::tools::panel::label::Label;
use crate::tools::panel::panel_row::PanelRow;
use crate::tools::panel::tab::Tab;
use crate::view::hints::Hint;
use crate::view::render::TOOLS_PLACEHOLDER;
use crate::view::rows::category_hue;
use crate::view::sheet::Sheet;
use crate::view::sheet::card::Card;
use crate::view::sheet::card_action::CardAction;
use crate::view::sheet::field::Field;
use crate::view::sheet::item::Item;
use crate::view::sheet::look::Look;
use crate::view::sheet::sheet_row::SheetRow;
use crate::view::sheet::tile::Tile;
use crate::view::sheet::trail::Trail;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::widgets::boxed::Shape;
use std::borrow::Cow;

const HOME_HINTS: [Hint; 5] = [(&["⏎"], "Run"), (&["→"], "Options"), (&["Tab"], "Category"), (&["a-z"], "Quick key"), (&["Esc"], "Close")];
const HOME_HINTS_NO_LETTERS: [Hint; 4] = [(&["⏎"], "Run"), (&["→"], "Options"), (&["Tab"], "Category"), (&["Esc"], "Close")];
const SEARCH_HINTS: [Hint; 2] = [(&["⏎"], "Run"), (&["Esc"], "Close")];
const SEARCH_CHIP_HINTS: [Hint; 3] = [(&["⏎"], "Run"), (&["←", "→"], "Choose"), (&["Esc"], "Close")];
/// A row with chips and none picked: Enter opens its choices.
const SEARCH_UNPICKED_HINTS: [Hint; 3] = [(&["⏎"], "Open"), (&["←", "→"], "Choose"), (&["Esc"], "Close")];

/// Whether `l` shows the panel: the Tools mode at an opened panel's root, its home or its search.
pub(in crate::view) fn shown(l: &Launcher) -> bool {
    l.tools().and_then(ToolsState::panel).is_some()
}

/// The entry whose detail card a level below the panel's root keeps (its choices, or the text it
/// asks for), the list pane's last column (exclusive) and the card's columns: none at the root,
/// without the panel, or in a box too narrow for the card (docs/features/tools-menu.md, "The command panel").
pub(in crate::view) fn level_card(l: &Launcher, b: &BoxLayout) -> Option<(usize, u16, (u16, u16))> {
    let t = l.tools()?;
    t.panel_size()?;
    let (Level::Choices { entry } | Level::Prompt { entry }) = t.level() else { return None };
    let g = geometry(b);
    Some((entry, g.list.1, g.card?))
}

/// `entry`'s detail card over `columns` and the rows `top..top + rows` of `grid` (a level below the
/// root: its choices are rows there, not chips).
pub(in crate::view) fn level_detail(
    l: &Launcher,
    entry: usize,
    columns: (u16, u16),
    rows: (usize, usize),
    grid: &mut [Grid],
    shapes: &mut Vec<Shape>,
) {
    if let Some(card) = l.tools().and_then(|t| card(t, entry, false)) {
        super::draw_card(&card, Look::Classic, columns, rows, (grid, 0), shapes);
    }
}

/// The list's rows: the open tab's at home; in the search one tool per result, in their order,
/// under their category's label (a root entry's group under Pinned's, where home lists it).
fn list_rows<'a>(l: &Launcher, t: &ToolsState, panel: &'a Panel) -> Cow<'a, [PanelRow]> {
    if !l.panel_search() {
        return Cow::Borrowed(&panel.rows);
    }
    let mut rows = Vec::with_capacity(l.results.len() * 2);
    let mut last = None;
    // The search's results are entries only (`matching::group_by_category`).
    let entries = l.results.iter().filter_map(|h| match h.source {
        Source::Tool(i) => match l.tool_rows().get(i).map(|r| r.id) {
            Some(RowId::Entry(e)) => Some(e),
            _ => None,
        },
        _ => None,
    });
    for e in entries {
        let label = t.catalog.entries.get(e).and_then(|x| x.category).map_or(Label::Pinned, Label::Category);
        if last != Some(label) {
            rows.push(PanelRow::Section(label));
            last = Some(label);
        }
        rows.push(PanelRow::Tool(e));
    }
    Cow::Owned(rows)
}

/// The selectable rows' entries, in row order.
fn row_tools(rows: &[PanelRow]) -> impl Iterator<Item = usize> + '_ {
    rows.iter().filter_map(|r| if let PanelRow::Tool(e) = *r { Some(e) } else { None })
}

/// The panel's tab names, borrowed from its catalog: `All`, then each category's.
fn tab_names<'a>(t: &'a ToolsState, panel: &Panel) -> Vec<Cow<'a, str>> {
    panel
        .tabs
        .iter()
        .map(|&tab| match tab {
            Tab::All => Cow::Borrowed("All"),
            Tab::Category(k) => Cow::Borrowed(t.catalog.categories.get(k).map_or("", |c| c.name.as_str())),
        })
        .collect()
}

/// A section label's dot and words: dim capitals; a category's after its hue's dot.
fn label_parts(t: &ToolsState, label: Label) -> (Option<Tint>, Cow<'static, str>) {
    match label {
        Label::Pinned => (Some(Tint::FgDim), Cow::Borrowed("PINNED")),
        Label::Recent => (Some(Tint::FgDim), Cow::Borrowed("RECENT")),
        Label::Category(k) => {
            let name = t.catalog.categories.get(k).map_or_else(String::new, |c| c.name.to_uppercase());
            (Some(category_hue(t, Some(k)).fg), Cow::Owned(name))
        }
        Label::Group(k) => {
            let name = t.binds().and_then(|b| b.groups.get(k)).map_or_else(String::new, |n| n.to_uppercase());
            (None, Cow::Owned(name))
        }
    }
}

/// A section label drawn at the list pane `list`.
pub(in crate::view) fn section(t: &ToolsState, label: Label, list: (u16, u16), g: &mut Grid) {
    let (dot, text) = label_parts(t, label);
    draw_label(dot, &text, (list.0 + 1, list.1), g);
}

/// The Super+X menu's panel as a sheet; none without a panel at `l`'s root.
pub(in crate::view) fn sheet<'a>(l: &'a Launcher) -> Option<Sheet<'a>> {
    let t = l.tools()?;
    let panel = t.panel()?;
    let search = l.panel_search();
    let list = list_rows(l, t, panel);
    let mut k = 0;
    let rows = list
        .iter()
        .map(|row| match *row {
            PanelRow::Section(label) => {
                let (dot, text) = label_parts(t, label);
                SheetRow::Label { dot, text }
            }
            PanelRow::Tool(e) => {
                k += 1;
                SheetRow::Item(item(l, t, e, k - 1, search))
            }
        })
        .collect();
    let selected = (!l.results.is_empty() && !l.selection_lost()).then_some(l.selected);
    let chosen = selected.and_then(|k| row_tools(&list).nth(k));
    let (hints, letter_hints): (&'static [Hint], _) = match chosen {
        Some(e) if search && t.chips(e).is_some() && t.chip(e).is_some() => (&SEARCH_CHIP_HINTS, None),
        Some(e) if search && t.chips(e).is_some() => (&SEARCH_UNPICKED_HINTS, None),
        _ if search => (&SEARCH_HINTS, None),
        _ => (&HOME_HINTS_NO_LETTERS, l.letters_live().then_some(&HOME_HINTS as &[Hint])),
    };
    let keys: &[&str] = if l.origin == Origin::Tools { &["Super", "X"] } else { &[] };
    Some(Sheet {
        look: Look::Panel,
        field: Field { text: &l.query, placeholder: TOOLS_PLACEHOLDER.into(), keys, crumb: None, masked: false },
        tabs: tab_names(t, panel),
        open_tab: Some(panel.active),
        rows,
        first: 0,
        selected,
        follow: (!l.results.is_empty()).then_some(l.selected),
        top: l.top,
        card: chosen.and_then(|e| card(t, e, search)),
        hints,
        letter_hints,
        message: l.message.as_deref(),
        empty: if search { "no match" } else { "nothing here" },
    })
}

/// A tool's tile: its glyph (its own, else its category's, else the generic folder) in its
/// category's hue, the category's, else the folder, drawn instead when no loaded face has its own.
fn tile(t: &ToolsState, entry: &Entry) -> Tile {
    let fallback = entry.category.and_then(|c| t.catalog.categories.get(c)).map_or(FOLDER, |c| c.icon);
    Tile { glyph: entry.icon.unwrap_or(fallback), fallback, tint: category_hue(t, entry.category).fg }
}

/// Whether Enter on the entry opens a level (its choices, or the text it asks for).
fn opens_level(e: &Entry) -> bool {
    !matches!(e.choices, Choices::None) || e.ask.is_some()
}

/// Tool `e`, the `k`-th of the list, as an item: its name (or its pending question; in the search
/// the matched characters in the accent), its description dim below (the category's name when it
/// has none: it says where the tool lives), or in the search its fixed choices as chips; at the
/// right of the first line its letter, its switch, `›` when it opens a level.
fn item<'a>(l: &'a Launcher, t: &'a ToolsState, e: usize, k: usize, search: bool) -> Item<'a> {
    let Some(entry) = t.catalog.entries.get(e) else {
        return Item {
            tile: None,
            name: Cow::Borrowed(""),
            name_style: Style::NORMAL,
            marks: &[],
            description: None,
            path: false,
            tall: true,
            trail: Trail::default(),
        };
    };
    // Its chips: in the search, for an entry with fixed choices, and the one picked if any.
    let chips = t.chips(e).filter(|_| search).map(|list| (list, t.chip(e)));
    let asked = match chips {
        Some((list, Some(picked))) if t.asking(RowId::Choice(e, picked)) => list.get(picked).map(|c| format!("{} · {c}? ⏎", entry.name)),
        _ if t.asking(RowId::Entry(e)) => l.tool_rows().get(k).filter(|r| r.id == RowId::Entry(e)).map(|r| t.question_text(r)),
        _ => None,
    };
    let (name, name_style, marks) = match asked {
        Some(q) => (Cow::Owned(q), Style::URGENT, &[][..]),
        // A dim row's name is muted whole, the search's marks too: it says why under it, and runs
        // nothing of its own.
        None if entry.blocked.is_some() => (Cow::Borrowed(entry.name.as_str()), Style::MUTED, &[][..]),
        None => (Cow::Borrowed(entry.name.as_str()), Style::NORMAL, if search { l.tool_marks(k) } else { &[] }),
    };
    let description =
        entry.description.as_deref().or_else(|| entry.category.and_then(|c| t.catalog.categories.get(c)).map(|c| c.name.as_str()));
    let trail = Trail {
        keyed: true,
        letter: entry.letter.filter(|_| l.letters_live()),
        switch: entry.has_state.then(|| t.state_of(e)),
        chevron: opens_level(entry) && chips.is_none(),
        chips,
        note: None,
    };
    // A tool always takes two lines, its second blank when it has nothing to say.
    Item {
        tile: Some(tile(t, entry)),
        name,
        name_style,
        marks,
        description: description.map(Cow::Borrowed),
        path: false,
        tall: true,
        trail,
    }
}

/// Tool `e`'s card: its tile, its name, its category and kind dim, its description, its actions
/// with their keys, and `Pinned` for a pinned tool. `search`: the tool's choices are its row's
/// chips, picked by ← and →.
fn card<'a>(t: &'a ToolsState, e: usize, search: bool) -> Option<Card<'a>> {
    let entry = t.catalog.entries.get(e)?;
    let kind = match entry.kind {
        EntryKind::Builtin(_) => "built-in",
        EntryKind::User(_) => "yours",
    };
    let meta = match entry.category.and_then(|c| t.catalog.categories.get(c)) {
        Some(c) => format!("{} · {kind}", c.name),
        None => kind.to_string(),
    };
    let chips = search && t.chips(e).is_some();
    Some(Card {
        tile: Some(tile(t, entry)),
        title: Cow::Borrowed(&entry.name),
        lines: vec![(Cow::Owned(meta), Style::MUTED)],
        path: None,
        description: entry.description.as_deref(),
        whole: false,
        actions: actions(entry).iter().map(|a| action_line(t, e, a, chips)).collect(),
        picked: None,
        // Whatever the open tab: All's Pinned section lists it.
        tail: t.catalog.is_pinned(e).then_some("Pinned"),
    })
}

/// An action's words and its keys, one or two (`chips`: the choices are the row's chips, picked
/// by ← and →). Borrowed but for a typed text's label and a quick key's letter.
fn action_line<'a>(t: &ToolsState, e: usize, action: &Action<'a>, chips: bool) -> CardAction<'a> {
    let enter = [Some(Cow::Borrowed("⏎")), None];
    let (label, keys) = match *action {
        Action::Run => (Cow::Borrowed("Run"), enter),
        Action::Open => (Cow::Borrowed("Open"), enter),
        Action::Choose if chips => (Cow::Borrowed("Choose"), [Some(Cow::Borrowed("←")), Some(Cow::Borrowed("→"))]),
        Action::Choose => (Cow::Borrowed("Choose"), [Some(Cow::Borrowed("→")), None]),
        Action::Type(label) => (Cow::Owned(format!("Type {label}")), enter),
        Action::Confirm => (Cow::Borrowed("Confirm"), [Some(Cow::Borrowed("⏎")), Some(Cow::Borrowed("⏎"))]),
        Action::Toggle => {
            let words = match t.state_of(e) {
                Some(true) => "Turn off",
                Some(false) => "Turn on",
                None => "Turn on/off",
            };
            (Cow::Borrowed(words), enter)
        }
        Action::QuickKey(c) => (Cow::Borrowed("Quick key"), [Some(Cow::Owned(c.to_string())), None]),
    };
    let [first, second] = keys;
    CardAction { label, keys: [first, second, None] }
}
