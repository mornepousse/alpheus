//! What one batch of inotify records says: which target a record is about, folded into one `Batch`.

use alpheus_base::sys::inotify::events::Events;
use alpheus_common::theme::settings::{DARK_FILE, LIGHT_FILE, THEME_FILE};

/// The files whose change re-resolves the theme.
pub const THEME_FILES: [&str; 3] = [THEME_FILE, DARK_FILE, LIGHT_FILE];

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
    pub(super) fn wd(self) -> Option<i32> {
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

/// The theme target of a scan: what it is on and the directory's own name.
pub(crate) type ThemeScan<'a> = (On, &'a [u8]);
/// The shield target of a scan: what it is on, the directory's name and the flag's name.
pub(crate) type ShieldScan<'a> = (On, &'a [u8], &'a [u8]);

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
