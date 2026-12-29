//! The wallpaper picker's pure part: the config, the folder's listing and the name guard.
//!
//! It reads `launcher.toml`'s `[wallpaper]` and finds the rotation's next name.
//!
//! Never: log (a file name, the folder or an argv never reaches one).
//! See: docs/configuration.md (`[wallpaper]`), docs/features/wallpaper.md ("How it is built")

pub mod app;
pub mod decode;
pub mod job;
pub(crate) mod surface;

#[cfg(test)]
use alpheus_base::files::images::{MAX_FILES, is_image_name, list, resolve_dir};
use alpheus_common::exec::argv::{Argv, ArgvError};
use alpheus_config::wallpaper as config;
pub(crate) use app::Out;
use config::FILE_PLACEHOLDER;
#[cfg(test)]
use config::{WallpaperConfig, parse_color, validate};

#[cfg(test)]
use alpheus_base::files::state_file::is_plain_name;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

/// `argv` with the element exactly `{file}` replaced by `file`, whole: a name with spaces or a
/// leading dash stays one argument (and `file` is absolute, so it never starts with `-`). `file` is
/// a `resolve_dir` folder joined to a listed name, both UTF-8, so the conversion never alters it.
pub fn fill(argv: &Argv, file: &Path) -> Result<Argv, ArgvError> {
    argv.fill(&[(FILE_PLACEHOLDER, &file.to_string_lossy())])
}

/// The name after `current` in `names`, wrapping; the first when `current` is absent or not listed.
pub fn next_after<'a>(names: &'a [String], current: Option<&str>) -> Option<&'a str> {
    let at = current.and_then(|c| names.iter().position(|n| n == c));
    let next = at.map_or(0, |i| (i + 1) % names.len());
    names.get(next).map(String::as_str)
}

#[cfg(test)]
mod tests;
