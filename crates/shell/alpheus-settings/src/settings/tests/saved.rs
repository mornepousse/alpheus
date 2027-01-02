//! Tests of the saved values: a key removed takes its emptied tables with it.

use crate::settings::overlay::overlay;
use crate::settings::tests::support::{k, saved};
use alpheus_bar::layout::target::Target;
use alpheus_bar::state::{bar::Bar, msg::Msg};
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_sources::network::{link::Link, net_state::NetState, reach::Reach};
use alpheus_vocab::power::{peripheral::Peripheral, peripheral_kind::PeripheralKind, power_state::PowerState};

/// A list saved from the control center is what was ticked there, or `vpn` could never be
/// unticked. What an unlisted `vpn` or `peripherals` would draw stays in `network` and `battery`.
#[test]
fn a_saved_module_list_keeps_an_unticked_vpn_out() {
    let (config, stale) = overlay(&BarConfig::default(), &saved(&[("modules", r#"["network", "battery"]"#)]));
    assert!(stale.is_empty(), "{stale:?}");
    assert_eq!(config.modules, vec![ModuleId::Network, ModuleId::Battery]);

    let mut bar = Bar::new(config);
    bar.apply(Msg::Network(Some(NetState::Online { link: Link::Wifi, vpns: 1, reach: Reach::Full, connectivity: 0 })));
    let mouse = Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(15), low: false };
    bar.apply(Msg::Battery(Some(PowerState { peripherals: vec![mouse], ..Default::default() })));
    let grid = bar.grid("HDMI-A-1", 100);
    let owner = |icon: char| {
        let at = grid.cells().iter().position(|c| c.ch == icon).unwrap_or_else(|| panic!("not drawn: {}", grid.text()));
        grid.target_at(at as u16).cloned()
    };
    assert_eq!(owner('\u{f0582}'), Some(Target::Module(ModuleId::Network)), "the VPN badge");
    assert_eq!(owner('\u{f037d}'), Some(Target::Module(ModuleId::Battery)), "the mouse's battery");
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
