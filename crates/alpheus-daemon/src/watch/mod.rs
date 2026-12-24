//! Hot reload of the theme: one inotify instance on the config directory
//! (~/.config/alpheus), one fd in the event loop — no thread, no timer. A write, rename, creation
//! or removal of theme.toml, colors.toml or colors-light.toml re-resolves the roles once per loop
//! dispatch (the callback drains every queued record first), and every surface is repainted once,
//! only when the roles changed. While the directory does not exist, its parent is watched until it
//! appears; when it goes, the watch falls back to the parent. inotify unavailable: one line, and the
//! theme files are read at startup only. Read-only: nothing here writes to the directory.
//!
//! It carries the Shield's flag too: a second watch descriptor in the same instance, so the mode
//! shows at once when something outside alpheus writes the flag, at no cost in threads or timers.
//!
//! Never:
//! - write, create or remove anything: the watch only watches
//!   (`the_theme_and_camera_watches_only_read`);
//! - make a second inotify instance for the Shield (`the_shield_watch_is_the_theme_watchs_instance`);
//! - name a path in a log line: the Shield's lines here are fixed words
//!   (`the_shield_logs_name_nothing`);
//! - keep a timer or wake the loop at rest: the descriptor is level-triggered and drained
//!   (`nothing_resident_while_the_launcher_is_closed`, and the themes' and Shield's
//!   `at_rest_no_wakeups_*` tests).
//!
//! See: docs/features/themes.md ("A change applies at once", and the symlinked configuration
//! directory), docs/features/shield.md ("Without a watch"), docs/decisions.md ("The Shield flag is
//! watched in the theme watch's inotify instance").

use crate::features::captures::SelectOut;
use crate::shell::popup::Popups;
use crate::startup::describe;
use crate::wayland::App;
use alpheus_bar::layout::placement::Placement;
use alpheus_base::log::write as log;
use alpheus_base::sys::inotify::Inotify;
use alpheus_base::sys::inotify::events::Events;
use alpheus_common::paths;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::{
    DARK_FILE, LIGHT_FILE, ModeSetting, ModuleColors, Resolved, Surface, THEME_FILE, ThemeSettings, effective_mode, load_settings_over,
    resolve_detailed, resolve_dir,
};
use alpheus_common::theme::{Mode, Roles};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode as Trigger, PostAction};
use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The files whose change re-resolves the theme.
pub const THEME_FILES: [&str; 3] = [THEME_FILE, DARK_FILE, LIGHT_FILE];

/// On the config directory: the four events, plus the directory itself going away.
const DIR_MASK: u32 = libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;
/// On its parent, while it does not exist: it being created or moved in.
const PARENT_MASK: u32 = libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_ONLYDIR;
/// On the Shield flag's directory: the flag's name appearing, going or being
/// renamed, and the directory itself going away.
const FLAG_DIR_MASK: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;
/// What the one watch descriptor is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum On {
    Dir(i32),
    /// The directory does not exist: its parent, until it appears.
    Parent(i32),
    /// Neither could be watched again after the directory went: nothing more comes.
    Nothing,
}

impl On {
    fn wd(self) -> Option<i32> {
        match self {
            On::Dir(wd) | On::Parent(wd) => Some(wd),
            On::Nothing => None,
        }
    }
}

/// What a drained batch of records means.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Batch {
    /// Re-resolve: a theme file changed, the directory came or went, or records were lost.
    pub theme: bool,
    /// The directory appeared (the parent was watched) or went (it was watched): watch anew.
    pub rearm: bool,
    /// Re-read the Shield flag: its name changed in its directory, the directory came or went, or
    /// records were lost.
    pub shield: bool,
    /// The flag's directory appeared or went: watch it anew.
    pub shield_rearm: bool,
}

/// Whether one record of the directory touches a theme file. A regular file just created is still
/// empty and its IN_CLOSE_WRITE follows, so a creation counts only for a symlink (`ln -sf`,
/// home-manager), which never gets one.
pub(crate) fn touches_theme(mask: u32, name: &[u8], is_link: &dyn Fn(&[u8]) -> bool) -> bool {
    if mask & libc::IN_ISDIR != 0 || !THEME_FILES.iter().any(|f| f.as_bytes() == name) {
        return false;
    }
    mask & (libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_DELETE) != 0 || (mask & libc::IN_CREATE != 0 && is_link(name))
}

/// Whether one record of the flag's directory is about the flag's name: any creation, removal or
/// rename of it (its content never matters, only its existence).
pub(crate) fn touches_flag(mask: u32, name: &[u8], flag_name: &[u8]) -> bool {
    mask & libc::IN_ISDIR == 0
        && name == flag_name
        && mask & (libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM) != 0
}

/// The theme target of a scan: what it is on and the directory's own name.
pub(crate) type ThemeScan<'a> = (On, &'a [u8]);
/// The shield target of a scan: what it is on, the directory's name and the flag's name.
pub(crate) type ShieldScan<'a> = (On, &'a [u8], &'a [u8]);

/// Every record of `buf` folded into one batch: a burst is one re-resolve and one re-read.
pub(crate) fn scan(buf: &[u8], theme: Option<ThemeScan>, shield: Option<ShieldScan>, is_link: &dyn Fn(&[u8]) -> bool) -> Batch {
    let mut b = Batch::default();
    for e in Events(buf) {
        if e.mask & libc::IN_Q_OVERFLOW != 0 {
            // records were lost: re-read to be sure
            b.theme |= theme.is_some();
            b.shield |= shield.is_some();
            continue;
        }
        match theme {
            Some((On::Dir(wd), _)) if e.wd == wd => {
                if e.mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED) != 0 {
                    b.theme = true;
                    b.rearm = true;
                } else if touches_theme(e.mask, e.name, is_link) {
                    b.theme = true;
                }
            }
            Some((On::Parent(wd), dir_name)) if e.wd == wd && e.mask & libc::IN_ISDIR != 0 && e.name == dir_name => {
                b.theme = true;
                b.rearm = true;
            }
            _ => {}
        }
        match shield {
            Some((On::Dir(wd), _, flag_name)) if e.wd == wd => {
                if e.mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED) != 0 {
                    b.shield = true;
                    b.shield_rearm = true;
                } else if touches_flag(e.mask, e.name, flag_name) {
                    b.shield = true;
                }
            }
            Some((On::Parent(wd), dir_name, _)) if e.wd == wd && e.mask & libc::IN_ISDIR != 0 && e.name == dir_name => {
                b.shield = true;
                b.shield_rearm = true;
            }
            _ => {}
        }
    }
    b
}

/// The lines of `now` that `before` did not have: a reload repeats no warning.
pub(crate) fn fresh<'a>(before: &'a [String], now: &'a [String]) -> impl Iterator<Item = &'a String> + 'a {
    now.iter().filter(move |w| !before.contains(w))
}

/// One watched directory: what its descriptor is on.
struct Target {
    dir: PathBuf,
    on: On,
}

impl Target {
    fn dir_name(&self) -> Vec<u8> {
        self.dir.file_name().map(|n| n.as_bytes().to_vec()).unwrap_or_default()
    }
}

/// The Shield flag's directory and the flag's name in it.
struct ShieldTarget {
    target: Target,
    flag_name: Vec<u8>,
}

/// The one inotify instance and its watches: the config directory (the theme files) and, with
/// `[shield]` configured, the Shield flag's directory. Each target arms and
/// fails on its own.
pub(crate) struct Watches {
    fd: Inotify,
    theme: Option<Target>,
    shield: Option<ShieldTarget>,
}

impl Watches {
    /// inotify on `theme_dir` (or on its parent while it does not exist) and, with a `flag`, on the
    /// flag's directory. Err only when inotify itself is unavailable; a target that cannot be
    /// armed logs its own line and is left out, the other unaffected.
    pub(crate) fn start(theme_dir: &Path, flag: Option<&Path>) -> Result<Watches, String> {
        let fd = Inotify::new()?;
        let theme = match arm(&fd, theme_dir, DIR_MASK, None) {
            Ok(on) => Some(Target { dir: theme_dir.to_path_buf(), on }),
            Err(e) => {
                log(&format!("theme: {}; theme files read at startup only", e.reason));
                None
            }
        };
        let shield = flag.and_then(|flag| {
            let (dir, name) = (flag.parent()?, flag.file_name()?);
            match arm(&fd, dir, FLAG_DIR_MASK, theme.as_ref().and_then(|t| t.on.wd())) {
                Ok(on) => Some(ShieldTarget { target: Target { dir: dir.to_path_buf(), on }, flag_name: name.as_bytes().to_vec() }),
                Err(e) => {
                    log(&shield_unwatched_line(&e));
                    None
                }
            }
        });
        let mut w = Watches { fd, theme, shield };
        w.settle();
        Ok(w)
    }

    /// Two descriptors that are one (an alias the paths do not show): inotify keeps one watch per
    /// inode, so the second `add` replaced the first one's mask. The shield target is dropped, the
    /// theme's mask put back, and the degraded mode applies.
    fn settle(&mut self) {
        let shared = match (&self.theme, &self.shield) {
            (Some(t), Some(s)) => t.on.wd().is_some() && t.on.wd() == s.target.on.wd(),
            _ => false,
        };
        if !shared {
            return;
        }
        self.shield = None;
        let restored = self.theme.as_ref().map(|t| {
            let (path, mask) = match t.on {
                On::Parent(_) => (t.dir.parent().unwrap_or(&t.dir), PARENT_MASK),
                _ => (t.dir.as_path(), DIR_MASK),
            };
            self.fd.add(path, mask).is_ok()
        });
        if restored == Some(false) {
            // The theme's directory went in between: wait for it again as at any loss.
            log("theme: mask not restored; watching again");
            self.rearm_theme();
        }
        log("shield: flag not watched (shares the config directory's watch)");
    }

    pub(crate) fn shield_armed(&self) -> bool {
        self.shield.as_ref().is_some_and(|s| s.target.on != On::Nothing)
    }

    #[cfg(test)]
    fn theme_on(&self) -> On {
        self.theme.as_ref().map_or(On::Nothing, |t| t.on)
    }

    #[cfg(test)]
    fn shield_on(&self) -> On {
        self.shield.as_ref().map_or(On::Nothing, |t| t.target.on)
    }

    pub(crate) fn theme_armed(&self) -> bool {
        self.theme.as_ref().is_some_and(|t| t.on != On::Nothing)
    }

    /// A duplicate of the inotify fd for the event loop (the same instance: reading either drains both).
    pub(crate) fn watch_fd(&self) -> io::Result<OwnedFd> {
        self.fd.watch_fd()
    }

    /// Reads every queued record (until EAGAIN) and folds them into one batch; watches anew the
    /// directory that came or went.
    pub(crate) fn drain(&mut self) -> Batch {
        let mut batch = Batch::default();
        let theme_name = self.theme.as_ref().map(Target::dir_name);
        let theme_dir = self.theme.as_ref().map(|t| t.dir.clone());
        let is_link = move |f: &[u8]| theme_dir.as_ref().is_some_and(|d| is_symlink(&d.join(OsStr::from_bytes(f))));
        let theme_scan = self.theme.as_ref().zip(theme_name.as_deref()).map(|(t, n)| (t.on, n));
        let shield_name = self.shield.as_ref().map(|s| s.target.dir_name());
        let shield_scan = self.shield.as_ref().zip(shield_name.as_deref()).map(|(s, n)| (s.target.on, n, s.flag_name.as_slice()));
        self.fd.drain(|chunk| {
            let b = scan(chunk, theme_scan, shield_scan, &is_link);
            batch.theme |= b.theme;
            batch.rearm |= b.rearm;
            batch.shield |= b.shield;
            batch.shield_rearm |= b.shield_rearm;
        });
        if batch.rearm {
            self.rearm_theme();
        }
        if batch.shield_rearm {
            self.rearm_shield();
        }
        if batch.rearm || batch.shield_rearm {
            self.settle();
        }
        batch
    }

    fn rearm_theme(&mut self) {
        let keep = self.shield.as_ref().and_then(|s| s.target.on.wd());
        let Some(t) = self.theme.as_mut() else { return };
        if let Some(wd) = t.on.wd() {
            self.fd.rm(wd);
        }
        t.on = match arm(&self.fd, &t.dir, DIR_MASK, keep) {
            Ok(on) => on,
            Err(e) => {
                log(&format!("theme: {}; theme files no longer watched", e.reason));
                On::Nothing
            }
        };
    }

    fn rearm_shield(&mut self) {
        let keep = self.theme.as_ref().and_then(|t| t.on.wd());
        let Some(s) = self.shield.as_mut() else { return };
        if let Some(wd) = s.target.on.wd() {
            self.fd.rm(wd);
        }
        s.target.on = match arm(&self.fd, &s.target.dir, FLAG_DIR_MASK, keep) {
            Ok(on) => on,
            Err(e) => {
                log(&shield_unwatched_line(&e));
                On::Nothing
            }
        };
    }
}

fn is_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// inotify follows a symlinked config directory to its target (the Nix store, with home-manager),
/// so replacing the link is never seen: one line at start says so.
fn symlink_line(dir: &Path) -> Option<String> {
    is_symlink(dir).then(|| "theme: the config directory is a symlink; replacing it is not seen until restart".to_string())
}

/// Why a target could not be armed: a fixed word for the OS reason (`log::kind_word`), never a path
/// (the theme's and the Shield's lines alike: the config directory and the flag's can name the user).
#[derive(Debug)]
struct ArmError {
    reason: String,
}

/// The Shield's log line for a flag that cannot be watched: the reason, never a path.
fn shield_unwatched_line(e: &ArmError) -> String {
    format!("shield: flag not watched ({})", e.reason)
}

/// The directory (with `mask`), or its parent when the directory does not exist.
fn arm(fd: &Inotify, dir: &Path, mask: u32, keep: Option<i32>) -> Result<On, ArmError> {
    arm_with(fd, dir, mask, keep, || {})
}

/// `arm`, with `between` run after the directory was found missing and before its parent is watched:
/// the window a test fills by creating the directory.
fn arm_with(fd: &Inotify, dir: &Path, mask: u32, keep: Option<i32>, between: impl FnOnce()) -> Result<On, ArmError> {
    match fd.add(dir, mask) {
        Ok(wd) => Ok(On::Dir(wd)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let Some(parent) = dir.parent() else {
                return Err(ArmError { reason: "no parent directory to wait in".into() });
            };
            between();
            let parent_wd = fd.add(parent, PARENT_MASK).map_err(|e| ArmError { reason: alpheus_base::log::kind_word(e.kind()).into() })?;
            // The directory may have appeared between the two calls, before the parent could tell:
            // looked for once more now that the parent is watched, so its creation is never missed. Once
            // found (or refused), the parent's watch is dropped, unless its descriptor is the other
            // target's (inotify gives one per inode).
            let drop_parent = || {
                if keep != Some(parent_wd) {
                    fd.rm(parent_wd);
                }
            };
            match fd.add(dir, mask) {
                Ok(wd) => {
                    drop_parent();
                    Ok(On::Dir(wd))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(On::Parent(parent_wd)),
                // Anything else cannot be waited out: an error, never a silent wait in the parent.
                Err(e) => {
                    drop_parent();
                    Err(ArmError { reason: alpheus_base::log::kind_word(e.kind()).into() })
                }
            }
        }
        Err(e) => Err(ArmError { reason: alpheus_base::log::kind_word(e.kind()).into() }),
    }
}

/// The flag to watch: the configured one, when Shield mode is on.
fn flag_to_watch(shield: Option<&crate::features::shield::app::ShieldApp>) -> Option<PathBuf> {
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
    out.into_iter().for_each(|out| state.map_shield(out));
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

/// A reload repaints when the roles changed or the bar's shape did (module colours, style, opacity):
/// the roles can be equal while the bar's look is not (see docs/features/themes.md).
fn repaint_needed(new: &Roles, old: &Roles, shape_changed: bool) -> bool {
    shape_changed || new != old
}

fn colours_name(mc: ModuleColors) -> &'static str {
    match mc {
        ModuleColors::None => "none",
        ModuleColors::Icons => "icons",
        ModuleColors::Full => "full",
        ModuleColors::Pills => "pills",
    }
}

/// What a reload changes in the bar's shape.
#[derive(Debug, PartialEq)]
pub(crate) struct ShapeChange {
    /// The module colours, the style, or the opacity under `ghost` changed: re-lay out and repaint.
    pub(crate) repaint: bool,
    /// Between two placements (floating's or the plain one): every bar's layer surface is reconfigured before it paints again.
    pub(crate) placement: bool,
    /// What changed, for the reload's line: ", module colours full, style islands, opacity 0.6".
    pub(crate) note: String,
}

/// Compares the settings in effect with the ones just read. Allocates only on a reload.
pub(crate) fn shape_change(old: &ThemeSettings, new: &ThemeSettings) -> ShapeChange {
    let mut note = String::new();
    if old.module_colors != new.module_colors {
        note.push_str(", module colours ");
        note.push_str(colours_name(new.module_colors));
    }
    if old.style != new.style {
        note.push_str(", style ");
        note.push_str(new.style.name());
    }
    // Only `ghost` reads the opacity: under any other style a new value changes no pixel.
    if new.style.parts().surface == Surface::Ghost && old.opacity != new.opacity {
        note.push_str(&format!(", opacity {}", new.opacity));
    }
    // Compared at a fixed height: only the shape of the placement matters here.
    let placement = Placement::for_style(old.style, 30) != Placement::for_style(new.style, 30);
    ShapeChange { repaint: !note.is_empty(), placement, note }
}

/// What a reload resolved.
pub(crate) struct Reload {
    pub(crate) settings: ThemeSettings,
    pub(crate) resolved: Resolved,
    /// theme.toml is empty and the settings in effect are not what an empty file means: kept.
    pub(crate) kept: bool,
}

/// `resolve_dir` for a reload. When theme.toml exists but holds nothing (empty or whitespace) — an
/// editor truncating it mid-save, or left empty on purpose — the settings in effect (`previous`)
/// stay, so a floating bar never flips to flat and back; the colour files and the portal's word
/// still apply (a new wallpaper, a dark/light switch). Startup does not go through here: an empty
/// file there is the defaults.
pub(crate) fn reload_settings(dir: &Path, saved: &ThemeSaved, previous: &ThemeSettings, portal: impl FnOnce() -> Option<Mode>) -> Reload {
    let blank = matches!(std::fs::read(dir.join(THEME_FILE)), Ok(text) if text.iter().all(u8::is_ascii_whitespace));
    if !blank {
        let (settings, resolved) = resolve_dir(dir, saved, portal);
        return Reload { settings, resolved, kept: false };
    }
    // `portal` is asked only in mode auto, as `resolve_dir` does.
    // The saved values still land on top of what is in effect: one saved a moment ago applies.
    let mut settings = previous.clone();
    saved.lay_over(&mut settings, &mut Vec::new());
    let portal = if settings.mode == ModeSetting::Auto { portal() } else { None };
    let resolved = resolve_detailed(&settings, effective_mode(settings.mode, portal), dir);
    let kept = load_settings_over(dir, saved).0 != settings;
    Reload { settings, resolved, kept }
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
            out.into_iter().for_each(|out| self.map_shield(out));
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

#[cfg(test)]
mod tests;
