//! `[wallpaper]`: its checks and the colour it reads.

use super::WallpaperConfig;

/// The one element of `then` replaced by the chosen file's absolute path, whole.
pub(crate) const FILE_PLACEHOLDER: &str = "{file}";

/// `dir` empty, or absolute or `~/…` without NUL; `then` by `check_command`. The messages name keys, never the folder nor an argument.
pub(crate) fn validate(w: &WallpaperConfig) -> Result<(), String> {
    if parse_color(&w.color).is_none() {
        return Err("wallpaper.color must be \"#rrggbb\"".into());
    }
    if !w.dir.is_empty() && (!(w.dir.starts_with('/') || w.dir.starts_with("~/")) || w.dir.contains('\0')) {
        return Err("wallpaper.dir must be an absolute path or start with \"~/\"".into());
    }
    check_command("wallpaper.then", &w.then)
}

/// `#rrggbb` (any case) as 0x00RRGGBB (XRGB8888, X = 0); None for anything else.
pub(crate) fn parse_color(s: &str) -> Option<u32> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// An empty `argv` passes (its key's presence is checked by the caller); otherwise a non-blank
/// program that is not `{file}`, and `{file}` as a whole element only, at most once.
fn check_command(key: &str, argv: &[String]) -> Result<(), String> {
    let Some(program) = argv.first() else { return Ok(()) };
    if program.trim().is_empty() {
        return Err(format!("{key}: empty program"));
    }
    if program.contains(FILE_PLACEHOLDER) {
        return Err(format!("{key}: the program must not contain \"{FILE_PLACEHOLDER}\""));
    }
    let whole = argv.iter().filter(|a| a.as_str() == FILE_PLACEHOLDER).count();
    let partial = argv.iter().any(|a| a.contains(FILE_PLACEHOLDER) && a.as_str() != FILE_PLACEHOLDER);
    if whole > 1 || partial {
        return Err(format!("{key} must hold \"{FILE_PLACEHOLDER}\" at most once, as a whole argument"));
    }
    Ok(())
}
