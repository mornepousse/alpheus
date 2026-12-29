//! `[shield]` once the config directory is known (moved out of `startup/run/mod.rs`, unchanged).

use std::path::{Path, PathBuf};

/// `[shield]` once the config directory is known: a partial table, or a flag whose watch would
/// share a descriptor with the theme's, turns Shield mode off, with the warning to log. The flag's
/// directory and its parent may equal neither the config directory nor its parent (compared as
/// written: an alias the paths do not show is caught when the watch arms). See docs/decisions.md,
/// "The Shield flag may not share a directory with alpheus's configuration".
pub(crate) fn resolve_shield(s: &mut alpheus_config::commands::shield_config::ShieldConfig, config_dir: &Path) -> Option<String> {
    if *s == alpheus_config::commands::shield_config::ShieldConfig::default() {
        return None;
    }
    let warning = if !s.configured() {
        Some("shield: needs flag, on and off; Shield mode off")
    } else {
        // Compared lexically normalised (`..` and `.` resolved as written).
        let flag = normalise(Path::new(&s.flag));
        let config_dir = &normalise(config_dir);
        let flag_dir = flag.parent();
        let mine = [flag_dir, flag_dir.and_then(Path::parent)];
        let theirs = [Some(config_dir.as_path()), config_dir.parent()];
        let shared = mine.iter().flatten().any(|m| theirs.iter().flatten().any(|t| m == t));
        shared.then_some("shield.flag: must not share a directory with alpheus's config; Shield mode off")
    };
    let warning = warning?;
    *s = alpheus_config::commands::shield_config::ShieldConfig::default();
    Some(warning.to_string())
}

/// `path` with its `.` and `..` components resolved lexically (no file system access; a `..` at
/// the root stays at the root).
fn normalise(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() && !path.has_root() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}
