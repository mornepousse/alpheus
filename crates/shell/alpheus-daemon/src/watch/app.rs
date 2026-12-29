//! The watch in the daemon: started with the loop, drained on the loop, and what a theme change does to `App`.

use crate::features::captures::SelectOut;
use crate::shell::popup::popups::Popups;
use crate::startup::run::read::describe;
use crate::watch::reload::{Reload, fresh, reload_settings, repaint_needed, shape_change};
use crate::watch::watches::{Watches, symlink_line};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::paths;
use alpheus_common::theme::settings::mode_setting::effective_mode;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode as Trigger, PostAction};
use std::path::PathBuf;

/// The flag to watch: the configured one, when Shield mode is on.
pub(super) fn flag_to_watch(shield: Option<&crate::features::shield::app::ShieldApp>) -> Option<PathBuf> {
    shield.map(|s| s.flag().to_path_buf())
}

/// Starts watching (`startup::run`, once the loop exists). Any failure: one line, the theme files
/// read at startup only (or the flag re-read in the degraded mode), the bar unaffected. The Shield
/// flag, when configured, is read once the watch is armed (nothing between the read and the arm
/// is missed).
pub(crate) fn start(state: &mut App, handle: &LoopHandle<'static, App>) {
    let dir = paths::config_dir();
    if let Some(line) = symlink_line(&dir) {
        log(&line);
    }
    let flag = flag_to_watch(state.shield.as_ref());
    let watch = match Watches::start(&dir, flag.as_deref()) {
        Ok(w) => Some(w),
        Err(e) => {
            log(&format!("theme: {e}; theme files read at startup only"));
            if flag.is_some() {
                log(&format!("shield: flag not watched ({e})"));
            }
            None
        }
    };
    let watch = watch.and_then(|w| attach(handle, w));
    state.theme.watch = watch;
    let out = state.shield.as_mut().map(|s| s.start());
    if let Some(out) = out {
        state.map_shield(out);
    }
}

/// The loop source for the instance, when either target is armed.
fn attach(handle: &LoopHandle<'static, App>, w: Watches) -> Option<Watches> {
    if !w.theme_armed() && !w.shield_armed() {
        return None;
    }
    let fd = match w.watch_fd() {
        Ok(fd) => fd,
        Err(e) => {
            log(&format!(
                "theme: could not watch the inotify fd ({}); theme files read at startup only",
                alpheus_base::log::kind_word(e.kind())
            ));
            return None;
        }
    };
    // Level-triggered: `drain` reads to EAGAIN, so the fd is never left readable at rest.
    let inserted = handle.insert_source(Generic::new(fd, Interest::READ, Trigger::Level), |_, _, app: &mut App| {
        app.watch_readable();
        Ok(PostAction::Continue)
    });
    if inserted.is_err() {
        log("theme: event loop refused the inotify source; theme files read at startup only");
        return None;
    }
    Some(w)
}

impl App {
    /// The inotify fd is readable (calloop callback): every queued record drained once, then one
    /// re-resolve of the theme and one re-read of the Shield flag at most.
    pub(crate) fn watch_readable(&mut self) {
        let Some(watch) = self.theme.watch.as_mut() else { return };
        let batch = watch.drain();
        if batch.theme {
            self.theme_changed();
        }
        if batch.shield {
            let quick = self.popup.quick().is_some();
            let out = self.shield.as_mut().map(|s| s.readable(quick, std::time::Instant::now()).1);
            if let Some(out) = out {
                self.map_shield(out);
            }
        }
    }

    /// Re-reads theme.toml and the colour files and resolves them for the mode in effect (the
    /// portal's word in mode auto). Every surface is repainted once when the roles
    /// changed; only warnings not logged at the last resolve are logged. A wallpaper colour file
    /// that exists but cannot be used (matugen caught mid-write) keeps the roles on screen:
    /// the bar never flashes to the default theme on a reload.
    pub(crate) fn theme_changed(&mut self) {
        let dir = paths::config_dir();
        let portal = self.theme.portal_mode;
        let Reload { settings, resolved, kept } = reload_settings(&dir, &self.settings.saved.theme, &self.theme.settings, || portal);
        if kept && !self.theme.blank_noted {
            self.theme.blank_noted = true;
            log("theme: theme.toml is empty, keeping the current settings until it is written");
        }
        let mode = effective_mode(settings.mode, portal);
        let warnings = resolved.lines();
        let mut new_lines = false;
        for w in fresh(&self.theme.warnings, &warnings) {
            log(w);
            new_lines = true;
        }
        self.theme.warnings = warnings;
        let shape = shape_change(&self.theme.settings, &settings);
        self.bar.module_colors = settings.module_colors;
        // The layout's spacing and the placement follow the bar's style: set before
        // any repaint or re-placement below.
        self.bar.style = settings.style;
        self.theme.settings = settings;
        // A switch to mode = "auto" starts following the portal (a no-op once tried, or when not
        // auto). After the store, never before: it reads `self.theme.settings`.
        self.follow_portal_if_auto();
        // The mode file for the TUI follows the mode in effect (a no-op when it did not change).
        self.publish_mode();
        if resolved.bad_file {
            if new_lines {
                log("theme: keeping the current colours until the colour file is usable");
            }
            // The shape is read from theme.toml, not from the colour file: it still applies.
            if shape.repaint {
                log(&format!("theme reloaded: {}", shape.note.trim_start_matches(", ")));
                self.restyle(shape.placement);
            }
            return;
        }
        if !repaint_needed(&resolved.roles, &self.roles, shape.repaint) {
            return;
        }
        self.roles = resolved.roles;
        log(&format!("theme reloaded: {}{}", describe(&self.theme.settings, mode), shape.note));
        self.restyle(shape.placement);
    }

    /// Every surface once, with the current roles: the bars, an open popup, the shown OSD pill, the
    /// launcher box, the quick notepad's box.
    pub(crate) fn repaint_all(&mut self) {
        self.bars_repaint();
        let (popups, mut ctx) = Popups::split(self);
        popups.repaint(&mut ctx);
        self.osd.repaint(&mut self.fonts, &self.roles, self.bar.config.height);
        let _ = self.launcher_guarded("theme", |app| {
            if let Some(open) = app.launcher.as_mut() {
                open.forget_frame();
            }
            app.launcher_redraw();
        });
        let _ = self.notes_guarded("theme", |app| app.notes.repaint(&mut app.fonts, &app.roles, app.bar.config.height));
        self.select_guarded("theme", |app| {
            app.select.repaint(&mut app.fonts, &app.roles, app.bar.config.height);
            SelectOut::Nothing
        });
        self.pick_guarded("theme", |app| app.pick.repaint(&mut app.fonts, &app.roles, app.bar.config.height));
    }
}
