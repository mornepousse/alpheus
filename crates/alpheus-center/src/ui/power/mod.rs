//! The Power tab's rows and its shortcut hint.
//!
//! The rows are the Battery section (its health and limit lines, then the charge limit button) when
//! the daemon reads a battery that can take a limit, then one row per button with a blank row between
//! them. A button is drawn by the shared item drawing in `row.rs`, and the question it asks is drawn
//! by `overlays.rs` (`confirm`); only Reboot and Power off ask (`PowerAction::needs_confirm`).
//! The section is hidden when the battery is off, and shows only the daemon's error when it cannot
//! be asked; the session buttons never depend on it.
//!
//! Never:
//! - change the state: everything here reads the keymap and fills a list of hints;
//! - run a tool or read a clock.
//!
//! See: docs/features/control-center.md.

use crate::app::App;
use crate::app::keymap::Keymap;
use crate::state::intent::action::Action;
use crate::state::intent::command::Command;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::ui::row::Row;
use alpheus_common::wire::battery::BatteryBody;

/// Adds the Power tab's rows to `rows`: the Battery section, then the buttons (`items`, in order).
pub(super) fn rows(app: &App, items: &[Item], rows: &mut Vec<Row>) {
    let mut first = 0;
    match &app.data.battery {
        Loadable::Ready(BatteryBody::On(b)) => {
            rows.push(Row::Heading("Battery"));
            if let Some(h) = b.health {
                rows.push(Row::Text(match b.cycles {
                    Some(c) => format!("Health {h} % ({c} cycles)"),
                    None => format!("Health {h} %"),
                }));
            }
            if let Some((start, end)) = b.limit {
                rows.push(Row::Text(format!("Limit {start} – {end} %")));
            }
            if matches!(items.first(), Some(Item::Button(Command::BatteryAsk(_)))) {
                rows.push(Row::Item(0));
                first = 1;
            }
            rows.push(Row::Blank);
        }
        Loadable::Failed(e) => {
            rows.push(Row::Heading("Battery"));
            rows.push(Row::Error(e.clone()));
            rows.push(Row::Blank);
        }
        Loadable::Loading | Loadable::Ready(BatteryBody::Off) => {}
    }
    for i in first..items.len() {
        if i > first {
            rows.push(Row::Blank);
        }
        rows.push(Row::Item(i));
    }
}

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab: activate the focused button.
pub(super) fn hints(pairs: &mut Vec<(String, &'static str)>, km: &Keymap) {
    pairs.push((km.label(Action::Activate), "Activate"));
}

#[cfg(test)]
mod tests;
