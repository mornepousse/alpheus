//! The saved theme keys: laid over theme.toml key by key, checked with its words, read with care.

use crate::theme::mode::Mode;
use crate::theme::saved::ThemeSaved;
use crate::theme::settings::mode_setting::ModeSetting;
use crate::theme::settings::module_colors::ModuleColors;
use crate::theme::settings::resolved::resolve_dir;
use crate::theme::settings::source::ThemeSource;
use crate::theme::settings::theme_settings::ThemeSettings;
use std::path::{Path, PathBuf};

/// `$TMPDIR/alpheus-<pid>-<name>`, emptied and created; removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("alpheus-{}-saved-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        TempDir(d)
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.0.join(file), text).unwrap();
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn saved(text: &str) -> ThemeSaved {
    ThemeSaved::from_table(toml::from_str(text).unwrap())
}

#[test]
#[expect(clippy::float_cmp, reason = "the opacity is the literal saved, stored unchanged")]
fn saved_over_theme_toml_over_default_key_by_key() {
    let dir = TempDir::new("precedence");
    dir.write("theme.toml", "theme = \"gruvbox\"\nmode = \"dark\"\nstyle = \"islands\"\n");
    let (s, _) = resolve_dir(&dir, &saved("mode = \"light\"\nopacity = 0.5\n"), || None);
    assert_eq!(s.mode, ModeSetting::Light, "saved over the file");
    assert_eq!(s.source, ThemeSource::Preset("gruvbox"), "the file's, not saved");
    assert_eq!(s.style.name(), "islands");
    assert_eq!(s.opacity, 0.5, "saved over the default");
    assert_eq!(s.module_colors, ModuleColors::default());
}

#[test]
#[expect(clippy::float_cmp, reason = "the opacity is the default constant, stored unchanged")]
fn an_invalid_saved_value_is_dropped_with_theme_tomls_words() {
    let dir = TempDir::new("invalid");
    dir.write("theme.toml", "mode = \"light\"\n");
    let (s, r) = resolve_dir(&dir, &saved("mode = \"blue\"\nopacity = 7.0\n"), || None);
    assert_eq!(s.mode, ModeSetting::Light, "what was under it stays");
    assert_eq!(s.opacity, ThemeSettings::default().opacity);
    let lines = r.lines();
    assert!(lines.iter().any(|l| l.starts_with("theme.toml: mode must be")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("opacity 7 is outside")), "{lines:?}");
}

#[test]
fn only_the_theme_table_is_kept() {
    let dir = TempDir::new("table");
    dir.write(
        "settings.toml",
        "height = 30\nmode = \"dark\"\n[launcher]\nmode = \"x\"\n[theme]\nmode = \"light\"\ncolors = { fg = \"#ffffff\" }\nunknown = 1\n",
    );
    let read = ThemeSaved::read(&dir);
    assert_eq!(read.table().len(), 1, "{read:?}");
    assert_eq!(read.get("mode").and_then(|v| v.as_str()), Some("light"));
}

#[test]
fn read_refuses_a_link_a_fifo_and_over_16_kib() {
    let dir = TempDir::new("refused");
    assert!(ThemeSaved::read(&dir).is_empty(), "absent");
    dir.write("real", "[theme]\nmode = \"light\"\n");
    std::os::unix::fs::symlink(dir.join("real"), dir.join("settings.toml")).unwrap();
    assert!(ThemeSaved::read(&dir).is_empty(), "a link");
    std::fs::remove_file(dir.join("settings.toml")).unwrap();
    let fifo = std::ffi::CString::new(dir.join("settings.toml").to_str().unwrap()).unwrap();
    // SAFETY: a valid NUL-terminated path in a directory of the test.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    assert!(ThemeSaved::read(&dir).is_empty(), "a FIFO");
    std::fs::remove_file(dir.join("settings.toml")).unwrap();
    dir.write("settings.toml", &format!("[theme]\nmode = \"light\"\n# {}\n", "x".repeat(17 * 1024)));
    assert!(ThemeSaved::read(&dir).is_empty(), "over 16 KiB");
    dir.write("settings.toml", "[theme]\nmode = \"light\"\n");
    assert!(!ThemeSaved::read(&dir).is_empty(), "a plain file reads");
}

#[test]
fn the_saved_mode_decides_the_roles() {
    let dir = TempDir::new("roles");
    let (s, r) = resolve_dir(&dir, &saved("mode = \"light\"\n"), || Some(Mode::Dark));
    let (_, light) = resolve_dir(&dir, &ThemeSaved::default(), || Some(Mode::Light));
    assert_eq!(s.mode, ModeSetting::Light);
    assert_eq!(r.roles, light.roles, "the portal says dark, the saved mode wins");
}
