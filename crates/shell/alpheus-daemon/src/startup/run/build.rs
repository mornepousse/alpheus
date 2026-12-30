//! What `run` builds before the loop runs: the plan the configuration asks for, and the fonts.
//!
//! It also builds the Wayland connection, the app and its event loop.

use super::{Core, Loaded, Plan};
use crate::startup::mail::Mail;
use crate::startup::wanted::{camera_wanted, keyboard_wanted, sound_scope, wanted_for};
use crate::wayland::App;
use alpheus_bar::state::bar::Bar;
use alpheus_bar::state::modules::needs::needs_of;
use alpheus_base::log::write as log;
use alpheus_base::sys::clock;
use alpheus_common::config::font::FontConfig;
use alpheus_common::exec::executor::Executor;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_paint::fonts::Fonts;
use smithay_client_toolkit::reexports::calloop::{EventLoop, channel};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::Connection;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use std::sync::Arc;

impl Plan {
    pub(super) fn of(config: &BarConfig) -> Plan {
        Plan {
            seconds: clock::has_seconds(&config.clock.format) || clock::has_seconds(&config.clock.date),
            want: wanted_for(needs_of(&config.modules, &config.osd).or(config.auto.needs())),
            scope: sound_scope(&config.modules, &config.osd),
            privacy: camera_wanted(&config.modules),
            keyboard: keyboard_wanted(&config.modules, &config.osd),
            camera_roots: (config.privacy.dev_dir.clone(), config.privacy.proc_dir.clone()),
            resources_config: config.resources.clone(),
        }
    }
}

/// Fonts, the Wayland connection, the app and its event loop, with the mail channel's two ends
/// (the receiver is returned to be inserted by `insert_core_sources`). None: the reason is logged
/// and `run` returns 1.
pub(super) fn build_app(loaded: Loaded, exec: &Arc<dyn Executor>) -> Option<(Core, channel::Channel<Mail>)> {
    let Loaded { config, theme_settings, roles, theme_warnings, wallpaper: _, settings, bar_warning } = loaded;
    // cosmic-text parses fonts with rayon: one thread is enough for a bar,
    // instead of one thread per core kept around for the whole session.
    // SAFETY: no other thread exists yet (sources and the guard start after).
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    let (fonts, missing_font) = load_fonts(&config)?;
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            log(&format!("no Wayland session: {word}", word = alpheus_base::log::error_word(&e)));
            return None;
        }
    };
    let (globals, file) = match registry_queue_init::<App>(&conn) {
        Ok(x) => x,
        Err(e) => {
            log(&format!("Wayland registry: {word}", word = alpheus_base::log::error_word(&e)));
            return None;
        }
    };
    let qh = file.handle();
    // The bar's tints and shape follow `module_colors` and `style` from its first paint (`Bar::new`
    // starts at none and flat).
    let mut bar = Bar::new(config);
    bar.module_colors = theme_settings.module_colors;
    bar.style = theme_settings.style;
    let mut state = match App::new(&globals, &qh, bar, theme_settings, roles, fonts, exec.clone()) {
        Ok(e) => e,
        Err(m) => {
            log(&m);
            return None;
        }
    };
    (state.theme.warnings, state.settings) = (theme_warnings, settings);
    state.config_errors = alpheus_notify::config_errors::ConfigErrorsApp::new(bar_warning).with_missing_font(missing_font);
    let event_loop: EventLoop<'static, App> = match EventLoop::try_new() {
        Ok(b) => b,
        Err(e) => {
            log(&format!("event loop: {word}", word = alpheus_base::log::error_word(&e)));
            return None;
        }
    };
    let handle = event_loop.handle();
    state.loop_handle = Some(handle.clone());
    state.map_displays(crate::features::displays::Out::Nothing);
    crate::features::clipboard::start_line(state.clipboard.as_ref(), state.bar.config.clipboard.enabled);
    state.clipboard_attach_at_start();
    if WaylandSource::new(conn.clone(), file).insert(handle.clone()).is_err() {
        log("Wayland source: could not insert");
        return None;
    }
    let (tx, rx) = channel::channel::<Mail>();
    state.mail = Some(tx.clone());
    Some((Core { handle, event_loop, qh, conn, tx, state }, rx))
}

/// The bar's fonts, a warning logged, with the configured family's name when it was not found
/// (another is used in its place); None (logged) when none can be loaded.
fn load_fonts(config: &BarConfig) -> Option<(Fonts, Option<String>)> {
    let (fonts, warning) = Fonts::load(&config.font, config.height).inspect_err(|m| log(m)).ok()?;
    warning.as_deref().inspect(|a| log(a));
    let missing = missing_family(warning.as_deref(), &config.font);
    Some((fonts, missing))
}

/// The configured family, when the loader's warning says it was replaced: that part is the
/// warning's first and starts with `font "`, a fallback's starts with `fallback font "`.
fn missing_family(warning: Option<&str>, font: &FontConfig) -> Option<String> {
    warning.filter(|w| w.starts_with("font \"")).map(|_| font.family.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOWHERE: &str = "alpheus-no-such-family";

    /// The real loader's warning, so a change of its words is seen here.
    #[test]
    fn a_configured_family_that_is_not_there_is_named() {
        let font = FontConfig { family: NOWHERE.into(), ..FontConfig::default() };
        let (_, warning) = Fonts::load(&font, 26).expect("fonts (nix develop)");
        assert_eq!(missing_family(warning.as_deref(), &font), Some(NOWHERE.into()), "{warning:?}");
    }

    #[test]
    fn a_missing_fallback_alone_is_not_a_missing_family() {
        let (found, _) = Fonts::load(&FontConfig::default(), 26).expect("fonts (nix develop)");
        let font = FontConfig { family: found.family().into(), fallback: vec![NOWHERE.into()], ..FontConfig::default() };
        let (_, warning) = Fonts::load(&font, 26).expect("fonts (nix develop)");
        assert!(warning.is_some(), "the fallback is warned of");
        assert_eq!(missing_family(warning.as_deref(), &font), None, "{warning:?}");
        assert_eq!(missing_family(None, &font), None);
    }
}
