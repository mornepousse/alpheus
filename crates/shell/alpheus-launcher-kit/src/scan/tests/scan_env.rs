//! The tests of `scan/scan_env.rs`.

use crate::desktop::locale::Locale;
use crate::scan::scan_env::ScanEnv;
use std::ffi::OsString;
use std::path::PathBuf;

fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let owned: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    move |k: &str| owned.iter().find(|(n, _)| n == k).map(|(_, v)| OsString::from(v))
}

fn texts(dirs: &[PathBuf]) -> Vec<&str> {
    dirs.iter().map(|p| p.to_str().unwrap()).collect()
}

#[test]
fn scan_env_defaults() {
    let e = ScanEnv::from_env(vars(&[("HOME", "/home/u")]));
    assert_eq!(texts(&e.app_dirs), ["/home/u/.local/share/applications", "/usr/local/share/applications", "/usr/share/applications"]);
    assert_eq!((e.path_dirs.len(), e.locale, e.desktops.len()), (0, None, 0));
    assert_eq!(texts(&ScanEnv::from_env(vars(&[])).app_dirs), ["/usr/local/share/applications", "/usr/share/applications"]);
}

#[test]
fn scan_env_keeps_nixos_order_and_drops_duplicates() {
    let e = ScanEnv::from_env(vars(&[
        ("HOME", "/home/u"),
        ("XDG_DATA_HOME", "/home/u/.local/share"),
        (
            "XDG_DATA_DIRS",
            "/home/u/.nix-profile/share:/etc/profiles/per-user/u/share:/run/current-system/sw/share::relative/share:/home/u/.nix-profile/share",
        ),
        ("PATH", "/run/wrappers/bin::/home/u/.nix-profile/bin:/run/current-system/sw/bin:/run/wrappers/bin:bin"),
        ("XDG_CURRENT_DESKTOP", "Hyprland:wlroots"),
        ("LANG", "fr_FR.UTF-8"),
    ]));
    assert_eq!(
        texts(&e.app_dirs),
        [
            "/home/u/.local/share/applications",
            "/home/u/.nix-profile/share/applications",
            "/etc/profiles/per-user/u/share/applications",
            "/run/current-system/sw/share/applications"
        ]
    );
    assert_eq!(texts(&e.path_dirs), ["/run/wrappers/bin", "/home/u/.nix-profile/bin", "/run/current-system/sw/bin"]);
    assert_eq!(e.desktops, ["Hyprland", "wlroots"]);
    assert_eq!(e.locale, Locale::parse("fr_FR"));
}
