//! The tests of `app.rs`.

use crate::watch::app::flag_to_watch;
use alpheus_common::exec::argv::Argv;
use std::path::PathBuf;

#[test]
fn no_flag_is_watched_without_a_shield_app() {
    assert_eq!(flag_to_watch(None), None);
    let c = alpheus_config::commands::shield_config::ShieldConfig {
        flag: "/var/lib/test-shield/on".into(),
        on: Some(Argv::fixed(&["x"])),
        off: Some(Argv::fixed(&["x"])),
        ..Default::default()
    };
    let app = crate::features::shield::app::ShieldApp::new(&c).unwrap();
    assert_eq!(flag_to_watch(Some(&app)), Some(PathBuf::from("/var/lib/test-shield/on")));
}
