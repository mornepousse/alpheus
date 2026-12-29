//! A user's file replaced in one go: a link to it stays a link, and no temporary file is left.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// Writes `bytes` as the whole of `path`, its directory created if needed: a temporary file beside
/// it, then a rename, so it is never half-written. A symlinked `path` (dotfiles managers) keeps its
/// link: the target is what gets replaced, so a read-only target (a store path) is an error, not a
/// silent swap for a regular file. The replaced file's permission bits are kept; a new file gets
/// `new_mode`, less the umask. The temporary file is `.<name>.tmp-<pid>`.
pub fn replace_file(path: &Path, bytes: &[u8], new_mode: u32) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file path"));
    };
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{}.tmp-{}", name.to_string_lossy(), std::process::id()));
    // A leftover of a killed run would fail `create_new`; a link here is removed, never followed.
    let _ = fs::remove_file(&tmp);
    let kept = fs::metadata(&target).ok().map(|m| m.permissions());
    let result = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(kept.as_ref().map_or(new_mode, PermissionsExt::mode))
        .open(&tmp)
        .and_then(|mut f| {
            // The umask took bits from the mode given to `open`.
            if let Some(kept) = kept {
                f.set_permissions(kept)?;
            }
            f.write_all(bytes)
        })
        .and_then(|()| fs::rename(&tmp, &target));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_path::TempPath;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_link_left_at_the_temporary_name_is_removed_not_followed() {
        let dir = TempPath::dir("replace-leftover");
        let (path, victim) = (dir.join("f"), dir.join("victim"));
        fs::write(&victim, "mine").unwrap();
        symlink(&victim, dir.join(format!(".f.tmp-{}", std::process::id()))).unwrap();
        replace_file(&path, b"new", 0o666).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "mine");
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(names(&dir), ["f", "victim"]);
    }

    #[test]
    fn a_replaced_file_keeps_its_permission_bits() {
        let dir = TempPath::dir("replace-mode");
        let path = dir.join("f");
        // 0o666 holds bits that the umask of a new file would take away.
        for mode in [0o600, 0o666] {
            fs::write(&path, "old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            replace_file(&path, b"new", 0o666).unwrap();
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o7777, mode);
        }
    }
}
