//! Tests of the saved values: a key removed takes its emptied tables with it.

use crate::settings::overlay::overlay;
use crate::settings::tests::support::{k, saved};
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};

/// `bar.toml`'s hand-written list gains the split modules; a list saved from the control center is
/// what was ticked there, or `vpn` could never be unticked.
#[test]
fn a_saved_module_list_keeps_an_unticked_vpn_out() {
    let (config, stale) = overlay(&BarConfig::default(), &saved(&[("modules", r#"["network", "battery"]"#)]));
    assert!(stale.is_empty(), "{stale:?}");
    assert_eq!(config.modules, vec![ModuleId::Network, ModuleId::Battery]);
}

#[test]
fn removing_a_key_prunes_its_tables() {
    let mut s = saved(&[("launcher.wallpaper.dir", r#""/walls""#), ("launcher.rows", "9"), ("auto.shield.trusted_wifi", r#"["home-5g"]"#)]);
    assert!(s.remove(k("launcher.wallpaper.dir")));
    assert!(!s.remove(k("launcher.wallpaper.dir")));
    assert_eq!(s.launcher.len(), 1, "the wallpaper table went with its last key");
    assert!(s.remove(k("auto.shield.trusted_wifi")) && s.bar.is_empty());
    assert_eq!(s.len(), 1);
}
