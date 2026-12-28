//! A file read without blocking and without growing past a cap.

use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The most a configuration file holds: far above any hand-written one, far below what would hurt
/// the resident memory of a program that reads it.
pub(crate) const CONFIG_CAP: u64 = 1 << 20;

/// A regular file opened for reading (symlinks followed). A FIFO, a device or a directory is an
/// error (`InvalidInput`) without being opened; the open never waits, and what was opened is checked
/// again, in case the path changed in between.
pub fn open_regular(path: &Path) -> io::Result<File> {
    let refused = || io::Error::new(io::ErrorKind::InvalidInput, "not a regular file");
    if !std::fs::metadata(path)?.is_file() {
        return Err(refused());
    }
    let file = open_without_waiting(path)?;
    if !file.metadata()?.is_file() {
        return Err(refused());
    }
    Ok(file)
}

/// The open step alone: it returns at once on a FIFO, and never takes a controlling terminal.
fn open_without_waiting(path: &Path) -> io::Result<File> {
    std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY).open(path)
}

/// A configuration file's text, read through `open_regular`. One over `CONFIG_CAP` is an error
/// (`FileTooLarge`), never a truncated text.
pub fn read_bounded(path: &Path) -> io::Result<String> {
    let mut text = Vec::new();
    open_regular(path)?.take(CONFIG_CAP + 1).read_to_end(&mut text)?;
    if text.len() as u64 > CONFIG_CAP {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, "file too large"));
    }
    String::from_utf8(text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.utf8_error()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::power::session_commands::SessionCommands;
    use crate::config::center::Config;
    use crate::config::font::font_config;
    use crate::config::terminals::launcher_terminals;
    use crate::displays::profiles;
    use crate::temp_path::{TempPath, mkfifo, promptly};
    use std::path::PathBuf;

    fn fifo(name: &str, file: &str) -> (TempPath, PathBuf) {
        let dir = TempPath::dir(name);
        let path = dir.join(file);
        mkfifo(&path);
        (dir, path)
    }

    /// The path may become a FIFO between `open_regular`'s check and its open.
    #[test]
    fn the_open_itself_does_not_wait_on_a_fifo() {
        let (_dir, path) = fifo("open-fifo", "file");
        promptly(move || open_without_waiting(&path).map(drop)).unwrap();
    }

    #[test]
    fn the_center_s_read_of_bar_toml_does_not_block_on_a_fifo() {
        let (_dir, path) = fifo("session-commands-fifo", "bar.toml");
        let message = promptly(move || SessionCommands::load(&path).1).unwrap();
        assert!(message.starts_with("bar.toml unreadable:"), "{message}");
    }

    #[test]
    fn the_font_of_a_fifo_bar_toml_is_the_default() {
        let (dir, _) = fifo("font-fifo", "bar.toml");
        let path = dir.to_path_buf();
        assert_eq!(promptly(move || font_config(&path)), font_config(Path::new("/nonexistent")));
    }

    #[test]
    fn the_terminals_of_a_fifo_launcher_toml_are_the_default() {
        let (_dir, path) = fifo("terminals-fifo", "launcher.toml");
        let message = promptly(move || launcher_terminals(&path).1);
        assert_eq!(message.as_deref(), Some("launcher.toml: unreadable, defaults used"));
    }

    #[test]
    fn a_fifo_config_toml_is_unreadable() {
        let (_dir, path) = fifo("config-toml-fifo", "config.toml");
        let message = promptly(move || Config::load(&path).1).unwrap();
        assert!(message.starts_with("config.toml unreadable:"), "{message}");
    }

    #[test]
    fn a_fifo_displays_toml_is_unreadable() {
        let (_dir, path) = fifo("displays-toml-fifo", "displays.toml");
        let message = promptly(move || profiles::load(&path).1).unwrap();
        assert!(message.starts_with("displays.toml unreadable:"), "{message}");
    }

    #[test]
    fn a_config_file_over_the_cap_is_refused_and_one_at_the_cap_is_read() {
        let dir = TempPath::dir("config-cap");
        let path = dir.join("config.toml");
        std::fs::write(&path, vec![b'#'; CONFIG_CAP as usize]).unwrap();
        assert_eq!(read_bounded(&path).unwrap().len() as u64, CONFIG_CAP);
        std::fs::write(&path, vec![b'#'; CONFIG_CAP as usize + 1]).unwrap();
        assert_eq!(read_bounded(&path).unwrap_err().kind(), io::ErrorKind::FileTooLarge);
    }
}
