//! The Displays tab's drawing: the profile bar, the scaled map, the output rows and the three boxes.
//! It also draws the shortcut hints, and the boxes that open over the tab (the settings panel, "Keep these settings?" and
//! saving a profile).
//!
//! `row::render` draws the rows this file lists (`rows`) with its shared item drawing, which calls
//! `draw_profiles` and `draw_output` for this tab's two kinds of item. The boxes are drawn by
//! `ui/overlays.rs`, which calls `keep`, `panel` and `save` here and supplies their frame. The state
//! they show is `app/center/tabs/displays/mod.rs`'s.
//!
//! Never:
//! - change the state: everything here reads the `App` and fills cells and the map of clickable
//!   regions;
//! - run a tool or read a clock: the countdown it shows is `Trial::remaining`, set by the tick.
//!
//! See: docs/features/displays.md, docs/features/control-center.md.

pub mod dialogs;
pub mod map;
pub mod output;

use crate::app::center::App;
use crate::app::center::tabs::displays::night_text;
use crate::input::keymap::Keymap;
use crate::look::shape::Shape;
use crate::state::intent::action::Action;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::ui::draw::truncate;
use crate::ui::hit::Target;
use crate::ui::ink::{self, Ink};
use crate::ui::row::{ItemRow, Row};
use alpheus_common::wire::night::NightBody;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Adds the Displays tab's rows to `rows`; `map_rows` is the height of the map.
pub(crate) fn rows(app: &App, map_rows: usize, rows: &mut Vec<Row>) {
    rows.push(Row::Item(0));
    rows.push(Row::Blank);
    match &app.data.displays {
        Loadable::Loading => rows.push(Row::Text("…".into())),
        Loadable::Failed(e) => rows.push(Row::Error(e.clone())),
        Loadable::Ready(outs) => {
            rows.push(Row::Heading("Map"));
            rows.extend((0..map_rows).map(Row::Map));
            rows.push(Row::Blank);
            rows.push(Row::Heading("Displays"));
            if outs.is_empty() {
                rows.push(Row::Text("no output".into()));
            }
            rows.extend((1..=outs.len()).map(Row::Item));
        }
    }
    // The night light's row, below the outputs: the item when the daemon has a light, else (a daemon
    // that answers displays but not the light) its refusal, in the row's place.
    if let Some(i) = app.items().iter().position(|i| *i == Item::NightLight) {
        rows.push(Row::Blank);
        rows.push(Row::Item(i));
    } else if let (Loadable::Ready(_), Loadable::Failed(e)) = (&app.data.displays, &app.data.night_auto) {
        rows.push(Row::Blank);
        rows.push(Row::Error(format!("Night light: {e}")));
    }
}

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, app: &App, km: &Keymap) {
    match app.focused() {
        Some(Item::DisplayProfiles) => {
            pairs.push((format!("{}/{}", km.label(Action::Left), km.label(Action::Right)), "Choose"));
            pairs.push((km.label(Action::Activate), "Apply"));
        }
        Some(Item::NightLight) => pairs.push((format!("{}/{}", km.label(Action::Left), km.label(Action::Right)), "Change")),
        _ => {
            pairs.push((km.label(Action::Toggle), "Toggle"));
            pairs.push((km.label(Action::Activate), "Adjust"));
        }
    }
}

/// Profile bar row: `"Profiles  [ Bureau ]  [ + Save current ]"`.
pub(crate) fn draw_profiles(row: &mut ItemRow<'_>) {
    let app = row.app();
    let th = &app.theme;
    let (body, y, lx, focused) = (row.body(), row.y(), row.lx(), row.focused());
    row.put(lx, "Profiles", row.name_style());
    let mut names: Vec<String> = app.displays.profiles.iter().map(|p| p.name.clone()).collect();
    names.push("+ Save current".to_string());
    let mut x = lx + 11;
    for (j, name) in names.iter().enumerate() {
        let chosen = focused && j == app.displays.profile_sel;
        let (w, gap) = if row.rail() {
            // The rail's chips: the chosen one filled with the tab's hue, the others on `raised`.
            let hue = crate::ui::rail::tab_hue(th, app.tab);
            let (fg, fill) = if chosen { (th.on_accent, hue) } else { (th.fg, th.raised) };
            let fill = if th.shape == Shape::Line && !chosen { th.muted } else { fill };
            let behind = row.under();
            (ink::chip(row.cells(), body, x, y, &format!(" {name} "), Ink { fg, fill, behind, bold: chosen }, th.shape), 1)
        } else {
            let style = if chosen { th.selected() } else { Style::default().fg(th.accent) };
            (row.put(x, &format!("[ {name} ]"), style), 2)
        };
        row.hit(Rect::new(x, y, w, 1), Target::DisplayProfile(j));
        x = x.saturating_add(w + gap);
    }
}

/// The night light's row: `Night light  ‹ auto ›`, `‹ on until 07:12 ›`, `in use` (dim), or what the
/// daemon refused to do, in the error colour.
pub(crate) fn draw_night(row: &mut ItemRow<'_>) {
    let app = row.app();
    let th = &app.theme;
    let (body, lx, under) = (row.body(), row.lx(), row.under());
    row.hit_row();
    row.put(lx, "Night light", row.name_style());
    let Loadable::Ready(state) = &app.data.night_auto else { return };
    let (text, style) = match (&app.displays.night_note, night_text(state)) {
        (Some(note), _) => (format!("✗ {note}"), Style::default().fg(th.error)),
        (None, Some(t)) if matches!(state, NightBody::On { in_use: true, .. }) => (t, Style::default().fg(th.ink(th.muted, under, 3.0))),
        (None, Some(t)) => (t, Style::default().fg(th.ink(th.accent, under, 4.5))),
        (None, None) => return,
    };
    row.put(lx + 14, &truncate(&text, usize::from(body.right().saturating_sub(lx + 14))), style);
}

/// Name of the output focused in the list, if any.
pub fn focused_output(app: &App) -> Option<String> {
    match app.focused() {
        Some(Item::Output(name)) => Some(name),
        _ => None,
    }
}
