//! Custom banner loader for the `beams` kinetic typography scene.
//!
//! Reads either `--text <TEXT>` or `$XDG_CONFIG_HOME/alpheus/saver.txt` (opened safely with
//! `O_NOFOLLOW | O_NONBLOCK`, regular file only, capped at 4 KiB), falling back to `"ALPHEUS"`.
//! A single-line banner is rasterized through the embedded 5×7 font; multi-line ASCII/block art
//! (e.g. a Figlet banner) is turned directly into a grid of kinetic cells.

use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub const DEFAULT_WORDMARK: &str = "ALPHEUS";
pub const MAX_FILE_BYTES: u64 = 4096;
pub const MAX_LINES: usize = 24;
pub const MAX_COLS: usize = 80;
pub const MAX_TEXT_CHARS: usize = 32;

/// Parsed banner source for `beams`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Banner {
    /// Short single-line wordmark rendered through the 5×7 bitmap font.
    Word(String),
    /// Multi-line ASCII or Unicode block art (`width`, `height`, filled cell coordinates `(x, y)`).
    Art { width: i32, height: i32, cells: Vec<(i32, i32)> },
}

impl Default for Banner {
    fn default() -> Self {
        Banner::Word(DEFAULT_WORDMARK.to_owned())
    }
}

impl Banner {
    /// Builds a `Banner` from a `--text` argument (trimmed, printable ASCII, max `MAX_TEXT_CHARS`).
    pub fn from_text(raw: &str) -> Option<Self> {
        let cleaned: String = raw.trim().chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(MAX_TEXT_CHARS).collect();
        let trimmed = cleaned.trim();
        if trimmed.is_empty() { None } else { Some(Banner::Word(trimmed.to_owned())) }
    }

    /// Parses raw text (e.g. from `saver.txt`) into either a single word or multi-line block art.
    pub fn parse(raw: &str) -> Self {
        let lines: Vec<&str> = raw.lines().take(MAX_LINES).collect();
        let non_empty: Vec<&str> = lines.iter().copied().filter(|l| !l.trim().is_empty()).collect();
        if non_empty.is_empty() {
            return Self::default();
        }
        if non_empty.len() == 1 {
            return Self::from_text(non_empty[0]).unwrap_or_default();
        }

        // Multi-line ASCII/block art: trim leading/trailing blank lines, keep indentation intact.
        let first = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(0);
        let last = lines.iter().rposition(|l| !l.trim().is_empty()).unwrap_or(first);
        let slice = &lines[first..=last];

        let mut cells = Vec::new();
        let mut max_x = 0_i32;
        for (y, line) in slice.iter().enumerate() {
            for (x, ch) in line.chars().take(MAX_COLS).enumerate() {
                if !ch.is_whitespace() && !ch.is_control() {
                    let xi = x as i32;
                    max_x = max_x.max(xi + 1);
                    cells.push((xi, y as i32));
                }
            }
        }
        if cells.is_empty() { Self::default() } else { Banner::Art { width: max_x.max(1), height: slice.len() as i32, cells } }
    }

    /// Loads `$config_dir/saver.txt` if present and safe; returns the default wordmark otherwise.
    pub fn load_from_dir(config_dir: &Path) -> Self {
        let path = config_dir.join("saver.txt");
        let Ok(file) = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(&path) else {
            return Self::default();
        };
        let Ok(meta) = file.metadata() else {
            return Self::default();
        };
        if !meta.file_type().is_file() || meta.len() > MAX_FILE_BYTES {
            return Self::default();
        }
        let mut buf = String::new();
        if file.take(MAX_FILE_BYTES).read_to_string(&mut buf).is_err() {
            return Self::default();
        }
        Self::parse(&buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_line_parses_as_word_and_empty_falls_back() {
        assert_eq!(Banner::parse("   \n  "), Banner::Word("ALPHEUS".into()));
        assert_eq!(Banner::parse("  nixos  \n"), Banner::Word("nixos".into()));
    }

    #[test]
    fn multiline_ascii_art_extracts_filled_cells() {
        let art = "\n  ## \n #  #\n  ## \n";
        let Banner::Art { width, height, cells } = Banner::parse(art) else {
            panic!("expected Art");
        };
        assert_eq!((width, height), (5, 3));
        assert_eq!(cells.len(), 6);
    }

    #[test]
    fn from_text_filters_control_chars_and_bounds_length() {
        let long = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789EXTRA";
        let Some(Banner::Word(w)) = Banner::from_text(long) else {
            panic!("expected Word");
        };
        assert_eq!(w.len(), MAX_TEXT_CHARS);
        assert_eq!(Banner::from_text("\t\n\x07"), None);
    }
}
