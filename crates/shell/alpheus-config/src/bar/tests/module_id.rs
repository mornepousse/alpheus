//! The modules' names, their default order and their places.

use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::modules::clock_config::ClockConfig;

#[test]
fn the_default_order_is_left_then_moving_zone_then_fixed_block() {
    use ModuleId as M;
    assert_eq!(
        ModuleId::defaults(),
        vec![
            M::Launcher,
            M::Workspaces,
            M::Window,
            M::Clock,
            M::Tray,
            M::Media,
            M::Timer,
            M::Privacy,
            M::Failed,
            M::Peripherals,
            M::Bluetooth,
            M::Vpn,
            M::Shield,
            M::Resources,
            M::Network,
            M::Volume,
            M::Battery,
            M::Notifications,
            M::Osd,
            M::Quick,
            M::Displays,
            M::Power,
        ]
    );
}

/// A list from before `vpn` and `peripherals` is taken as written: `network` and `battery` draw
/// for the module that is not named, so nothing is inserted.
#[test]
fn a_hand_written_list_is_taken_as_written() {
    use ModuleId::{Battery, Network};
    let read = BarConfig::from_text("modules = [\"battery\", \"network\"]").unwrap();
    assert_eq!(read.modules, vec![Battery, Network]);
    assert!(BarConfig::from_text("modules = [\"network\", \"network\"]").unwrap_err().contains("duplicate module \"network\""));
}

#[test]
fn the_clock_is_centred_by_default() {
    assert!(ClockConfig::default().center);
}

#[test]
fn vpn_and_peripherals_sit_after_their_parents_and_take_bindings() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(ModuleId::ALL.len(), 24);
    assert_eq!(at(ModuleId::Vpn), at(ModuleId::Network) + 1);
    assert_eq!(at(ModuleId::Peripherals), at(ModuleId::Battery) + 1);
    assert_eq!((ModuleId::Vpn.name(), ModuleId::Peripherals.name()), ("vpn", "peripherals"));
    assert!(ModuleId::Vpn.bindable() && ModuleId::Peripherals.bindable());
}

#[test]
fn launcher_module_first_by_default_and_removable() {
    assert_eq!(ModuleId::ALL[0], ModuleId::Launcher);
    assert_eq!(ModuleId::Launcher.name(), "launcher");
    let c = BarConfig::from_text("modules = [\"clock\", \"launcher\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Clock, ModuleId::Launcher], "named \"launcher\" in bar.toml, placed anywhere");
    let c = BarConfig::from_text("modules = [\"workspaces\", \"clock\"]").unwrap();
    assert!(!c.modules.contains(&ModuleId::Launcher), "removable");
    for m in ModuleId::ALL {
        let parsed = BarConfig::from_text(&format!("modules = [\"{}\"]", m.name())).unwrap();
        assert_eq!(parsed.modules, vec![m], "name() is the bar.toml name of {m:?}");
    }
}

/// `power` parses, is the last of `ALL`, and the default order ends with the
/// power button.
#[test]
fn the_power_module_parses_and_ends_the_default_order() {
    assert_eq!(ModuleId::Power.name(), "power");
    assert_eq!(ModuleId::ALL.last(), Some(&ModuleId::Power));
    let c = BarConfig::from_text("modules = [\"clock\", \"power\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Clock, ModuleId::Power]);
    assert_eq!(BarConfig::default().modules.last(), Some(&ModuleId::Power));
}

#[test]
fn the_privacy_module_sits_after_media_and_parses() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Privacy), at(ModuleId::Media) + 1, "right after media");
    assert_eq!(ModuleId::Privacy.name(), "privacy");
    assert!(BarConfig::default().modules.contains(&ModuleId::Privacy), "on by default");
    let c = BarConfig::from_text("modules = [\"privacy\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Privacy, ModuleId::Clock]);
}

#[test]
fn shield_sits_right_after_privacy_and_is_on_by_default() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Shield), at(ModuleId::Privacy) + 1, "right after privacy");
    assert_eq!(ModuleId::Shield.name(), "shield");
    assert!(BarConfig::default().modules.contains(&ModuleId::Shield), "on by default");
    let c = BarConfig::from_text("modules = [\"shield\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Shield, ModuleId::Clock]);
}

#[test]
fn the_failed_module_sits_after_shield_and_is_on_by_default() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Failed), at(ModuleId::Shield) + 1, "right after shield");
    assert_eq!(ModuleId::Failed.name(), "failed");
    assert!(BarConfig::default().modules.contains(&ModuleId::Failed));
    let c = BarConfig::from_text("modules = [\"failed\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Failed, ModuleId::Clock]);
}

#[test]
fn the_timer_module_sits_just_before_the_clock() {
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Timer) + 1, at(ModuleId::Clock));
    assert_eq!(ModuleId::Timer.name(), "timer");
    assert!(BarConfig::default().modules.contains(&ModuleId::Timer));
}

/// The keyboard module is opt-in: a `bar.toml` without `modules` does not get it (it would read
/// the layout on every snapshot for a bar that never asked), but it parses and sits after the title.
#[test]
fn keyboard_is_not_a_default_module() {
    assert!(!BarConfig::default().modules.contains(&ModuleId::Keyboard));
    assert!(!BarConfig::from_text("").unwrap().modules.contains(&ModuleId::Keyboard));
    let others: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| !matches!(m, ModuleId::Keyboard | ModuleId::Custom)).collect();
    let mut defaults = BarConfig::default().modules;
    defaults.sort_unstable();
    assert_eq!(defaults, others, "every other module, once");
    assert_eq!(ModuleId::Keyboard.name(), "keyboard");
    let at = |m| ModuleId::ALL.iter().position(|x| *x == m).unwrap();
    assert_eq!(at(ModuleId::Keyboard), at(ModuleId::Window) + 1, "right after the title");
    let c = BarConfig::from_text("modules = [\"keyboard\", \"clock\"]").unwrap();
    assert_eq!(c.modules, vec![ModuleId::Keyboard, ModuleId::Clock]);
}

#[test]
fn custom_is_not_a_default_module_and_validates_slots() {
    assert!(!BarConfig::default().modules.contains(&ModuleId::Custom));
    assert!(BarConfig::default().custom.is_empty());
    assert!(!ModuleId::Custom.bindable());
    let c = BarConfig::from_text(
        "modules = [\"custom\", \"clock\"]\n[[custom]]\nid = \"weather\"\nttl = 1800\nleft = [\"foot\", \"-e\", \"show\"]\n",
    )
    .unwrap();
    assert_eq!(c.modules, vec![ModuleId::Custom, ModuleId::Clock]);
    assert_eq!(c.custom.len(), 1);
    assert_eq!(c.custom[0].id, "weather");
    assert_eq!(c.custom[0].ttl, 1800);
    assert!(c.custom[0].has_binding());

    for bad in [
        "[[custom]]\nid = \"\"\n",
        "[[custom]]\nid = \"UPPER\"\n",
        "[[custom]]\nid = \"a\"\n[[custom]]\nid = \"a\"\n",
        "[[custom]]\nid = \"a\"\nttl = 86401\n",
    ] {
        assert!(BarConfig::from_text(bad).is_err(), "{bad}");
    }
    let nine: String = (0..9).fold(String::new(), |mut text, i| {
        text.push_str("[[custom]]\nid = \"s");
        text.push_str(&i.to_string());
        text.push_str("\"\n");
        text
    });
    assert!(BarConfig::from_text(&nine).unwrap_err().contains("at most 8"));
}
