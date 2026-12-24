//! One function per page that carries a saved change to what is running; each answers how far it
//! got (`Applied`). The pages' own lots fill them in; until then a change is saved and read at the
//! next start.

use super::applied::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::page::Page;

mod auto;
mod bar;
mod launcher;
mod notify;
mod theme;

/// Applies the change of `key` (its value already saved and, for a bar key, in `app.bar.config`).
pub fn apply(app: &mut App, key: &'static Key) -> Applied {
    match key.page {
        Page::Bar => bar::apply(app, key),
        Page::Launcher => launcher::apply(app, key),
        Page::Notifications => notify::apply(app, key),
        Page::Automations => auto::apply(app, key),
        Page::Appearance => theme::apply(app, key),
    }
}

#[cfg(test)]
mod tests;
