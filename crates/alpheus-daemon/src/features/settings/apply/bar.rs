//! The bar page's changes, carried to what is running: the clock's tick, the bar's size and
//! fonts, the layout, the resources reader. What a key reaches is one table (`steps`), so each
//! reach is tested without a compositor.
//!
//! Never:
//! - rebuild the fonts more than once for one change (a height change rebuilds them with the new
//!   height, a font change with the new face), or keep the old ones' caches;
//! - arm a second clock source or a second resources timer: the clock's source is replaced
//!   (`ClockTick`), the reader is rebuilt by its own timer (`SettingsApp::reader`);
//! - log a font name: the lines (`font_replaced`, `fonts_not_rebuilt`) say only that fonts were replaced or not rebuilt.

use crate::features::settings::applied::Applied;
use crate::wayland::App;
use alpheus_base::sys::clock::has_seconds;
use alpheus_common::settings::keys::Key;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_paint::fonts::Fonts;

/// What the change of one key has to reach (the layout and the surfaces are always repainted).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Steps {
    /// `Fonts` rebuilt (the face, the size and the height are what it measures).
    pub fonts: bool,
    /// The bar's layer surfaces get the new size and exclusive zone.
    pub placement: bool,
    /// The clock's tick period is chosen again.
    pub clock: bool,
    /// The resources reader follows the new `[resources]`.
    pub reader: bool,
}

pub(super) fn steps(path: &str) -> Steps {
    let none = Steps::default();
    match path {
        "height" => Steps { fonts: true, placement: true, ..none },
        "font.family" | "font.size" | "font.fallback" => Steps { fonts: true, ..none },
        "clock.format" | "clock.date" => Steps { clock: true, ..none },
        "resources.show" | "resources.disk_mounts" => Steps { reader: true, ..none },
        // `modules` (the layout), `clock.calendar` (the click zone), `clock.week_numbers` (the next open).
        _ => none,
    }
}

/// Whether the clock's format or date shows seconds: the period its source ticks at.
pub(super) fn wants_seconds(config: &BarConfig) -> bool {
    has_seconds(&config.clock.format) || has_seconds(&config.clock.date)
}

pub(super) fn apply(app: &mut App, key: &'static Key) -> Applied {
    let steps = steps(key.path);
    let mut applied = Applied::Now;
    if steps.fonts && !rebuild_fonts(app) {
        applied = Applied::AtNextStart;
    }
    if steps.clock
        && let Some(handle) = app.loop_handle.clone()
    {
        let seconds = wants_seconds(&app.bar.config);
        app.settings.clock.follow(&handle, seconds, crate::startup::run::clock_source);
    }
    if steps.reader && app.bar.config.modules.contains(&ModuleId::Resources) {
        app.settings.reader = Some(app.bar.config.resources.clone());
    }
    // The placement first (a moved bar holds its paint until its configure), then every surface.
    app.restyle(steps.placement);
    applied
}

/// `Fonts` again from the configuration in effect; the old ones, with their glyph caches, are
/// dropped. False: nothing usable was found, the old fonts stay.
fn rebuild_fonts(app: &mut App) -> bool {
    let Some(fonts) = fresh_fonts(&app.bar.config) else { return false };
    app.fonts = fonts;
    alpheus_paint::memory::release_memory();
    true
}

/// The fonts `config` asks for, with empty caches. The face, the size and the height are all the
/// rebuild reads, so a height change and a font change each cost one.
pub(super) fn fresh_fonts(config: &BarConfig) -> Option<Fonts> {
    match Fonts::load(&config.font, config.height) {
        Ok((fonts, warning)) => {
            if warning.is_some() {
                crate::features::settings::font_replaced();
            }
            Some(fonts)
        }
        Err(_) => {
            crate::features::settings::fonts_not_rebuilt();
            None
        }
    }
}
