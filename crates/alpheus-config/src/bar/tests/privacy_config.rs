//! What a whole `bar.toml` gives for `privacy_config.rs`.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::modules::privacy_config::PrivacyConfig;
use std::path::PathBuf;

#[test]
fn privacy_defaults_and_settings() {
    assert_eq!(BarConfig::default().privacy, PrivacyConfig::default());
    assert_eq!(BarConfig::default().privacy.dev_dir, PathBuf::from("/dev"));
    assert_eq!(BarConfig::default().privacy.proc_dir, PathBuf::from("/proc"));
    assert_eq!(BarConfig::from_text("height = 22").unwrap().privacy, PrivacyConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[privacy]\nignore = [\"obs\"]\n").unwrap();
    assert_eq!(c.privacy.ignore, vec!["obs".to_string()]);
}

#[test]
fn privacy_roots_default_and_parse() {
    let c = BarConfig::from_text("[privacy]\ndev_dir = \"/tmp/x\"\nproc_dir = \"/tmp/y\"\n").unwrap();
    assert_eq!(c.privacy.dev_dir, PathBuf::from("/tmp/x"));
    assert_eq!(c.privacy.proc_dir, PathBuf::from("/tmp/y"));
    let c = BarConfig::from_text("[privacy]\nignore = [\"obs\"]\n").unwrap();
    assert_eq!((c.privacy.dev_dir, c.privacy.proc_dir), (PathBuf::from("/dev"), PathBuf::from("/proc")));
}

#[test]
fn privacy_roots_must_be_absolute() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[privacy]\ndev_dir = \"dev\"").contains("privacy.dev_dir must be an absolute path"));
    assert!(err("[privacy]\nproc_dir = \"proc\"").contains("privacy.proc_dir must be an absolute path"));
}

#[test]
fn privacy_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[privacy]\nother = 1").contains("other"), "unknown key refused");
    assert!(BarConfig::from_text("[privacy]\nignore = \"obs\"").is_err(), "a list, not a string");
    let (c, w) = BarConfig::load(&file("privacy", "[privacy]\nother = 1\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("other")));
}
