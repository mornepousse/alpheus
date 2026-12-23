//! Tests of the Theme tab's file (`theme_file.rs`): the theme list, the in-place editing of
//! `theme.toml` line by line, and the write (temporary file, symlink, unreadable file).

use std::io;

use super::super::theme_file::*;

pub(super) fn scratch(name: &str) -> alpheus_common::temp_path::TempPath {
    alpheus_common::temp_path::TempPath::new(&format!("appearance-{name}"))
}

#[test]
fn writing_creates_the_directory_and_leaves_no_temporary_file() {
    let tmp = scratch("create");
    let dir = tmp.join("not").join("yet");
    write_settings(&dir, &[("theme", "nord"), ("mode", "dark")]).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"nord\"\nmode = \"dark\"\n");
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["theme.toml"], "the temporary file was renamed away");
}

#[test]
fn writing_edits_the_existing_file_and_keeps_the_rest() {
    let dir = scratch("edit");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("theme.toml"), "# mine\ntheme = \"gruvbox\"\n[colors]\nfg = \"#ffffff\"\n").unwrap();
    write_settings(&dir, &[("theme", "dracula")]).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "# mine\ntheme = \"dracula\"\n[colors]\nfg = \"#ffffff\"\n");
}

#[test]
fn a_read_only_directory_is_an_error_and_the_file_is_untouched() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("ro");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("theme.toml"), "theme = \"nord\"\n").unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let r = write_settings(&dir, &[("theme", "gruvbox")]);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err(), "{r:?}");
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"nord\"\n");
}

#[test]
fn a_symlinked_theme_toml_stays_a_link_and_its_target_is_written() {
    let dir = scratch("link");
    let real = scratch("link-real");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("mine.toml"), "# mine\ntheme = \"nord\"\n").unwrap();
    std::os::unix::fs::symlink(real.join("mine.toml"), dir.join("theme.toml")).unwrap();
    write_settings(&dir, &[("theme", "gruvbox")]).unwrap();
    assert!(std::fs::symlink_metadata(dir.join("theme.toml")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(real.join("mine.toml")).unwrap(), "# mine\ntheme = \"gruvbox\"\n");
}

#[test]
fn a_symlink_to_a_read_only_target_is_an_error_and_stays_untouched() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("link-ro");
    let real = scratch("link-ro-real");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("mine.toml"), "theme = \"nord\"\n").unwrap();
    std::os::unix::fs::symlink(real.join("mine.toml"), dir.join("theme.toml")).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o555)).unwrap();
    let r = write_settings(&dir, &[("theme", "gruvbox")]);
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err(), "{r:?}");
    assert!(std::fs::symlink_metadata(dir.join("theme.toml")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(real.join("mine.toml")).unwrap(), "theme = \"nord\"\n");
}

#[test]
fn an_unreadable_theme_toml_is_never_overwritten() {
    let dir = scratch("dir-as-file");
    std::fs::create_dir_all(dir.join("theme.toml")).unwrap();
    assert!(write_settings(&dir, &[("theme", "nord")]).is_err());
    assert!(dir.join("theme.toml").is_dir());
}

#[test]
fn an_empty_file_gets_both_lines() {
    assert_eq!(set_keys("", &[("theme", "nord"), ("mode", "dark")]), "theme = \"nord\"\nmode = \"dark\"\n");
    assert_eq!(set_keys("", &[("mode", "auto")]), "mode = \"auto\"\n");
    assert_eq!(set_keys("", &[]), "");
}

#[test]
fn a_file_with_only_colors_keeps_them_below_the_new_lines() {
    let t = "[colors]\naccent = \"#ff8800\"\n";
    assert_eq!(set_keys(t, &[("theme", "nord")]), "theme = \"nord\"\n\n[colors]\naccent = \"#ff8800\"\n");
}

#[test]
fn an_existing_line_is_replaced_in_place_and_the_rest_kept_byte_for_byte() {
    let t =
        "# my look\n\n  theme   =   \"gruvbox\"  # old\n# mode next\nmode = \"auto\"\n\n[colors]\n# theme = \"x\"\naccent = \"#ff8800\"";
    let out = set_keys(t, &[("theme", "tokyo-night"), ("mode", "light")]);
    assert_eq!(
        out,
        "# my look\n\n  theme = \"tokyo-night\"\n# mode next\nmode = \"light\"\n\n[colors]\n# theme = \"x\"\naccent = \"#ff8800\""
    );
}

#[test]
fn a_theme_key_inside_a_table_is_never_touched() {
    let t = "[colors]\ntheme = \"#101010\"\n";
    let out = set_keys(t, &[("theme", "nord")]);
    assert_eq!(out, "theme = \"nord\"\n\n[colors]\ntheme = \"#101010\"\n");
    let t = "mode = \"dark\"\n[other]\nmode = \"keep\"\n";
    assert_eq!(set_keys(t, &[("mode", "light")]), "mode = \"light\"\n[other]\nmode = \"keep\"\n");
}

#[test]
fn a_missing_mode_is_inserted_after_the_last_top_level_line() {
    let t = "theme = \"nord\"\n# note\n[colors]\nfg = \"#ffffff\"\n";
    assert_eq!(set_keys(t, &[("mode", "dark")]), "theme = \"nord\"\nmode = \"dark\"\n# note\n[colors]\nfg = \"#ffffff\"\n");
}

#[test]
fn with_no_table_the_lines_go_at_the_end_even_without_a_final_newline() {
    assert_eq!(set_keys("# hi", &[("theme", "nord")]), "# hi\ntheme = \"nord\"\n");
    assert_eq!(set_keys("theme = \"nord\"", &[("mode", "auto")]), "theme = \"nord\"\nmode = \"auto\"\n");
}

#[test]
fn setting_the_same_values_twice_changes_nothing() {
    let t = "# c\n[colors]\nfg = \"#fff\"\n";
    let once = set_keys(t, &[("theme", "nord"), ("mode", "dark")]);
    assert_eq!(set_keys(&once, &[("theme", "nord"), ("mode", "dark")]), once);
}

#[test]
fn the_comment_glued_to_a_table_stays_with_it() {
    let t = "# colour overrides\n[colors]\nfg = \"#fff\"\n";
    assert_eq!(set_keys(t, &[("mode", "dark")]), "mode = \"dark\"\n\n# colour overrides\n[colors]\nfg = \"#fff\"\n");
}

#[test]
fn a_key_that_only_starts_with_theme_is_not_theme() {
    let t = "theme_extra = 1\n";
    assert_eq!(set_keys(t, &[("theme", "nord")]), "theme_extra = 1\ntheme = \"nord\"\n");
}

#[test]
fn crlf_lines_keep_their_ending_when_replaced() {
    assert_eq!(set_keys("theme = \"a\"\r\nmode = \"b\"\r\n", &[("theme", "nord")]), "theme = \"nord\"\r\nmode = \"b\"\r\n");
}

#[test]
fn module_colors_is_set_replaced_and_inserted_like_the_others() {
    assert_eq!(set_keys("", &[("module_colors", "full")]), "module_colors = \"full\"\n");
    assert_eq!(
        set_keys("", &[("theme", "nord"), ("mode", "dark"), ("module_colors", "none")]),
        "theme = \"nord\"\nmode = \"dark\"\nmodule_colors = \"none\"\n"
    );
    let t = "# mine\nmodule_colors = \"icons\"  # old\ntheme = \"nord\"\n\n[colors]\nmodule_colors = \"keep\"\nfg = \"#fff\"\n";
    assert_eq!(
        set_keys(t, &[("module_colors", "full")]),
        "# mine\nmodule_colors = \"full\"\ntheme = \"nord\"\n\n[colors]\nmodule_colors = \"keep\"\nfg = \"#fff\"\n",
        "replaced in place, the one in [colors] untouched"
    );
    assert_eq!(
        set_keys("theme = \"nord\"\n[colors]\nfg = \"#fff\"\n", &[("module_colors", "none")]),
        "theme = \"nord\"\nmodule_colors = \"none\"\n[colors]\nfg = \"#fff\"\n"
    );
    assert_eq!(set_keys("module_colors_x = 1\n", &[("module_colors", "none")]), "module_colors_x = 1\nmodule_colors = \"none\"\n");
    assert_eq!(set_keys("module_colors = \"icons\"\r\n", &[("module_colors", "full")]), "module_colors = \"full\"\r\n");
}

#[test]
fn module_colors_is_written_atomically_through_a_symlink() {
    let dir = scratch("colors-link");
    let real = scratch("colors-link-real");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("mine.toml"), "# mine\ntheme = \"nord\"\n").unwrap();
    std::os::unix::fs::symlink(real.join("mine.toml"), dir.join("theme.toml")).unwrap();
    write_settings(&dir, &[("module_colors", "full")]).unwrap();
    assert!(std::fs::symlink_metadata(dir.join("theme.toml")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(real.join("mine.toml")).unwrap(), "# mine\ntheme = \"nord\"\nmodule_colors = \"full\"\n");
    let names: Vec<_> = std::fs::read_dir(&real).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["mine.toml"], "no temporary file left");
}

#[test]
fn style_is_set_replaced_and_inserted_like_the_others() {
    assert_eq!(set_keys("", &[("style", "islands")]), "style = \"islands\"\n");
    assert_eq!(
        set_keys("", &[("theme", "nord"), ("mode", "dark"), ("module_colors", "pills"), ("style", "powerline")]),
        "theme = \"nord\"\nmode = \"dark\"\nmodule_colors = \"pills\"\nstyle = \"powerline\"\n"
    );
    let t = "# mine\nstyle = \"flat\"  # old\nopacity = 0.6\n\n[colors]\nstyle = \"keep\"\n";
    assert_eq!(
        set_keys(t, &[("style", "ghost")]),
        "# mine\nstyle = \"ghost\"\nopacity = 0.6\n\n[colors]\nstyle = \"keep\"\n",
        "replaced in place, opacity kept byte for byte, the one in [colors] untouched"
    );
    assert_eq!(set_keys("style_x = 1\n", &[("style", "flat")]), "style_x = 1\nstyle = \"flat\"\n");
    assert_eq!(set_keys("style = \"flat\"\r\n", &[("style", "floating")]), "style = \"floating\"\r\n");
}

#[test]
fn style_is_written_atomically_and_alone() {
    let dir = scratch("style");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("theme.toml"), "theme = \"nord\"\nopacity = 0.5\n").unwrap();
    write_settings(&dir, &[("style", "underline")]).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"nord\"\nopacity = 0.5\nstyle = \"underline\"\n");
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["theme.toml"], "no temporary file left");
}

#[test]
fn only_a_refusal_of_the_filesystem_falls_back() {
    assert!(falls_back(&io::Error::from(io::ErrorKind::PermissionDenied)));
    assert!(falls_back(&io::Error::from(io::ErrorKind::ReadOnlyFilesystem)));
    assert!(!falls_back(&io::Error::from(io::ErrorKind::NotFound)));
    assert!(!falls_back(&io::Error::other("disk on fire")));
    assert!(!falls_back(&io::Error::from(io::ErrorKind::InvalidData)));
}
