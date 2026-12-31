use super::super::actions::bound::*;
use super::super::actions::direct::*;
use super::super::actions::*;
use super::super::button::Button;
use crate::layout::target::Target;
use crate::state::bar::Bar;
use crate::state::msg::Msg;
use alpheus_common::exec::argv::Argv;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::popup::module_popup::ModulePopup;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::power_state::PowerState;

#[test]
fn no_media_click_is_a_command() {
    let bar = bar();
    for b in [Button::Left, Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(command(&bar, "DP-1", &Target::Module(ModuleId::Media), b), None, "{b:?}: a D-Bus call, never a process");
    }
}

pub(super) fn bar() -> Bar {
    let mut b = Bar::new(BarConfig::default());
    b.apply(Msg::Compositor(Some(example())));
    b
}

pub(super) fn workspace(reference: &str, output: &str) -> Target {
    Target::Workspace { reference: reference.into(), output: output.into() }
}

/// The action of a command run as written.
pub(super) fn act(v: &[&str]) -> Option<ClickAction> {
    argv(v).map(ClickAction::Run)
}

/// The managed window, asked for a tab.
#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn center(tab: &str) -> Option<ClickAction> {
    Some(ClickAction::Center(CenterAsk { tab: Some(tab.into()), then: None }))
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
pub(super) fn argv(v: &[&str]) -> Option<Argv> {
    Some(Argv::new(v.iter().map(|s| s.to_string()).collect()).unwrap())
}

#[test]
fn left_click_goes_to_the_workspace() {
    let b = bar();
    assert_eq!(command(&b, "HDMI-A-1", &workspace("4", "HDMI-A-1"), Button::Left), argv(&["alpheus-wm", "workspace", "4", "HDMI-A-1"]));
    assert_eq!(
        command(&b, "DVI-I-1", &workspace("name:web", "DVI-I-1"), Button::Left),
        argv(&["alpheus-wm", "workspace", "name:web", "DVI-I-1"])
    );
    assert_eq!(command(&b, "HDMI-A-1", &workspace("4", "HDMI-A-1"), Button::Right), None);
    assert_eq!(command(&b, "HDMI-A-1", &workspace("4", "HDMI-A-1"), Button::Middle), None);
}

#[test]
fn workspace_name_with_special_characters_stays_one_argument() {
    // {workspace} and {output} are substituted in each argv element,
    // never through `sh -c` nor by concatenating into a shell string: a
    // workspace name with spaces, ";" or "$(…)" stays a single literal
    // argument (neither cut nor interpreted).
    let b = bar();
    let c = workspace("my workspace; $(rm -rf ~)", "HDMI-A-1");
    assert_eq!(command(&b, "HDMI-A-1", &c, Button::Left), argv(&["alpheus-wm", "workspace", "my workspace; $(rm -rf ~)", "HDMI-A-1"]));
}

#[test]
fn reference_literally_containing_a_placeholder_not_resubstituted() {
    // A workspace reference that literally contains "{output}"
    // (unlikely, but possible) must not be rewritten by the {output}
    // substitution: {workspace} and {output} are replaced in a SINGLE
    // pass over the TEMPLATE, never in two successive passes over the
    // result (the second would run back over what the first inserted).
    let b = bar();
    let c = workspace("name:{output}", "HDMI-A-1");
    assert_eq!(command(&b, "HDMI-A-1", &c, Button::Left), argv(&["alpheus-wm", "workspace", "name:{output}", "HDMI-A-1"]));
}

#[test]
fn command_configurable_in_bar_toml() {
    let mut b = bar();
    b.config.workspaces.command = Argv::fixed(&["my-tool", "--go", "{workspace}"]);
    assert_eq!(command(&b, "HDMI-A-1", &workspace("4", "HDMI-A-1"), Button::Left), argv(&["my-tool", "--go", "4"]));
}

#[test]
fn wheel_goes_to_the_neighboring_workspace_without_wrapping() {
    let b = bar();
    // HDMI-A-1: 2 (visible), 4, 5.
    let c = workspace("2", "HDMI-A-1");
    assert_eq!(command(&b, "HDMI-A-1", &c, Button::WheelDown), argv(&["alpheus-wm", "workspace", "4", "HDMI-A-1"]));
    assert_eq!(command(&b, "HDMI-A-1", &c, Button::WheelUp), None, "first workspace: we don't wrap");
    // DVI-I-1: 3 (visible), web.
    assert_eq!(
        command(&b, "DVI-I-1", &workspace("3", "DVI-I-1"), Button::WheelDown),
        argv(&["alpheus-wm", "workspace", "name:web", "DVI-I-1"])
    );
    let waiting = Bar::new(BarConfig::default());
    assert_eq!(command(&waiting, "HDMI-A-1", &c, Button::WheelDown), None);
}

pub(super) fn full() -> Bar {
    let mut b = bar();
    b.apply(Msg::Sound(Some(SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() })));
    b.apply(Msg::Network(Some(NetState::Offline)));
    b.apply(Msg::Bluetooth(Some(BtState::On { devices: vec![] })));
    b.apply(Msg::Battery(Some(PowerState {
        laptop: Some(Battery { percent: 93, charge: Charge::Charging }),
        peripherals: vec![],
        ..Default::default()
    })));
    b.apply(Msg::Resources(Sample { cpu: Some(12), memory: Some(61), temperature: Some(60), ..Sample::default() }));
    b
}

/// A bar without the quick panel: `quick` out of `modules`.
pub(super) fn without_quick(mut b: Bar) -> Bar {
    b.config.modules.retain(|m| *m != ModuleId::Quick);
    b
}

#[test]
fn volume_clicks_tab_mute_and_wheel() {
    let b = without_quick(full());
    let v = Target::Module(ModuleId::Volume);
    assert_eq!(action(&b, "HDMI-A-1", &v, Button::Left), center("sound"));
    assert_eq!(command(&b, "HDMI-A-1", &v, Button::Middle), argv(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]));
    assert_eq!(action(&b, "HDMI-A-1", &v, Button::Right), center("sound"));
    assert_eq!(command(&b, "HDMI-A-1", &v, Button::WheelUp), argv(&["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]));
    assert_eq!(command(&b, "HDMI-A-1", &v, Button::WheelDown), argv(&["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%-"]));
}

/// The middle click toggles the default source's mute, the quick panel's
/// command; the left click is the popup's (no command), the other buttons nothing.
#[test]
fn a_middle_click_on_privacy_toggles_the_source_mute() {
    for b in [full(), without_quick(full())] {
        assert_eq!(module_action(&b, ModuleId::Privacy, Button::Middle), act(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]));
        for bt in [Button::Left, Button::Right, Button::WheelUp, Button::WheelDown] {
            assert_eq!(module_action(&b, ModuleId::Privacy, bt), None, "{bt:?}");
        }
    }
}

#[test]
fn indicators_open_their_tab() {
    let b = without_quick(full());
    for (m, tab) in [(ModuleId::Network, "network"), (ModuleId::Bluetooth, "bluetooth"), (ModuleId::Battery, "power")] {
        let t = Target::Module(m);
        assert_eq!(action(&b, "eDP-1", &t, Button::Left), center(tab), "{m:?}");
        assert_eq!(action(&b, "eDP-1", &t, Button::Right), center(tab), "{m:?}");
        for other in [Button::Middle, Button::WheelUp, Button::WheelDown] {
            assert_eq!(command(&b, "eDP-1", &t, other), None, "{m:?} {other:?}");
        }
    }
}

/// The left click opens the popup (no command), the right click runs
/// `[actions] resources`; the other buttons do nothing.
#[test]
fn resources_left_opens_the_popup_right_runs_the_monitor() {
    let mut b = without_quick(full());
    b.config.actions.resources = Argv::fixed(&["foot", "htop"]);
    let r = Target::Module(ModuleId::Resources);
    assert_eq!(command(&b, "eDP-1", &r, Button::Left), None);
    assert_eq!(command(&b, "eDP-1", &r, Button::Right), argv(&["foot", "htop"]));
    for other in [Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(command(&b, "eDP-1", &r, other), None, "{other:?}");
    }
    assert_eq!(module_popup_of(&r, Button::Left, false), Some(ModulePopup::Resources));
    assert_eq!(module_popup_of(&r, Button::Right, false), None);
}

/// A left or right click on the failed count opens the Diagnostics tab through `open_tab`;
/// no other click does anything.
#[test]
fn a_left_click_opens_the_diag_tab() {
    let b = full();
    let t = Target::Module(ModuleId::Failed);
    assert_eq!(action(&b, "eDP-1", &t, Button::Left), center("diagnostics"));
    assert_eq!(action(&b, "eDP-1", &t, Button::Right), center("diagnostics"));
    for other in [Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(command(&b, "eDP-1", &t, other), None, "{other:?}");
    }
    assert_eq!(module_popup_of(&t, Button::Left, true), None, "no popup");
}

/// With `[actions] open_tab` empty (the default) a click on a module's tab asks the managed window;
/// set, the command runs as given and the window is not asked.
#[test]
fn a_bar_click_with_default_open_tab_opens_the_managed_window() {
    let b = without_quick(full());
    let v = Target::Module(ModuleId::Volume);
    assert!(b.config.actions.open_tab.is_none());
    assert_eq!(action(&b, "eDP-1", &v, Button::Left), center("sound"));
    assert_eq!(command(&b, "eDP-1", &v, Button::Left), None, "no command to run");
    let mut set = b;
    set.config.actions.open_tab = Some(Argv::fixed(&["my-panel", "{tab}"]));
    assert_eq!(action(&set, "eDP-1", &v, Button::Left), act(&["my-panel", "sound"]), "a set open_tab runs as given");
}

#[test]
fn click_commands_configurable_in_bar_toml() {
    let mut b = without_quick(full());
    b.config.actions.open_tab = Some(Argv::fixed(&["my-panel", "--tab={tab}", "{output}"]));
    b.config.actions.resources = Argv::fixed(&["foot", "htop"]);
    assert_eq!(
        command(&b, "eDP-1", &Target::Module(ModuleId::Volume), Button::Left),
        argv(&["my-panel", "--tab=sound", "{output}"]),
        "only {{tab}} is a placeholder here"
    );
    assert_eq!(command(&b, "eDP-1", &Target::Module(ModuleId::Resources), Button::Right), argv(&["foot", "htop"]));
}

/// With the panel, the left click is its popup's (no command), the right click
/// opens the TUI tab; the wheel is unchanged.
#[test]
fn with_the_quick_panel_the_right_click_opens_the_tab() {
    let b = full();
    for (m, tab) in [(ModuleId::Volume, "sound"), (ModuleId::Network, "network"), (ModuleId::Bluetooth, "bluetooth")] {
        let t = Target::Module(m);
        assert_eq!(command(&b, "eDP-1", &t, Button::Left), None, "{m:?}: the panel's");
        assert_eq!(action(&b, "eDP-1", &t, Button::Right), center(tab), "{m:?}");
    }
    let v = Target::Module(ModuleId::Volume);
    assert_eq!(command(&b, "eDP-1", &v, Button::WheelUp), argv(&["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]));
    assert_eq!(command(&b, "eDP-1", &Target::Module(ModuleId::Battery), Button::Left), None, "the panel's");
}

#[test]
fn a_tray_icon_runs_no_command() {
    use alpheus_sources::session::tray::item_key::ItemKey;
    let t = Target::TrayItem(ItemKey { owner: ":1.7".into(), path: "/StatusNotifierItem".into() });
    for b in [Button::Left, Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(command(&full(), "eDP-1", &t, b), None, "{b:?}");
    }
}

#[test]
fn a_custom_slot_runs_its_own_button_commands() {
    use crate::input::actions::bound::{Bound, bound};
    use crate::input::actions::click::target_module;
    let cfg = BarConfig::from_text(
        "modules = [\"custom\", \"clock\"]\n[[custom]]\nid = \"weather\"\nleft = [\"show-weather\", \"{output}\"]\nright = [\"refresh-weather\"]\n",
    )
    .unwrap();
    let bar = Bar::new(cfg);
    let target = Target::CustomSlot("weather".into());
    assert_eq!(target_module(&target), ModuleId::Custom);
    assert_eq!(command(&bar, "eDP-1", &target, Button::Left), None, "custom slots go through bound");
    assert_eq!(bound(&bar, "eDP-1", &target, Button::Left), Some(Bound::Run(Argv::fixed(&["show-weather", "eDP-1"]))));
    assert_eq!(bound(&bar, "eDP-1", &target, Button::Right), Some(Bound::Run(Argv::fixed(&["refresh-weather"]))));
    assert_eq!(bound(&bar, "eDP-1", &target, Button::Middle), None);
    assert_eq!(bound(&bar, "eDP-1", &Target::CustomSlot("other".into()), Button::Left), None);
}

const BUTTONS: [Button; 5] = [Button::Left, Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown];

/// `full()`'s feeds and a bell, under `config`.
fn drawn(config: BarConfig) -> Bar {
    let mut b = full();
    b.config = config;
    b.apply(Msg::Notifications(alpheus_vocab::notify::notify_view::NotifyView { unread: 2, dnd: false, serving: true }));
    b
}

/// A bar where every module draws, with and without the quick panel, and the same with empty
/// `[bindings.<module>]` tables: the same zones (an empty table adds no `Passive` one), and every
/// zone and button gives the same command and popup, and no binding.
#[test]
fn empty_bindings_change_no_click_byte_for_byte() {
    for quick in [true, false] {
        let (mut a, mut b) =
            (drawn(BarConfig::default()), drawn(BarConfig::from_text("[bindings.volume]\n[bindings.clock]\n[bindings.window]").unwrap()));
        assert_eq!(b.config.bindings.len(), 3, "three empty tables, the window's among them (it has no zone of its own)");
        if !quick {
            (a, b) = (without_quick(a), without_quick(b));
        }
        for output in ["HDMI-A-1", "DVI-I-1"] {
            let (ga, gb) = (a.grid(output, 240), b.grid(output, 240));
            assert_eq!(ga.zones(), gb.zones(), "{output}: the same zones");
            assert!(ga.zones().iter().any(|z| z.target == Target::Module(ModuleId::Clock)), "the clock is drawn");
            for z in ga.zones() {
                for bt in BUTTONS {
                    assert_eq!(command(&a, output, &z.target, bt), command(&b, output, &z.target, bt), "{z:?} {bt:?}");
                    assert_eq!(
                        module_popup_of(&z.target, bt, quick),
                        module_popup_of(&z.target, bt, b.config.modules.contains(&ModuleId::Quick)),
                        "{z:?} {bt:?}"
                    );
                    assert_eq!(bound(&b, output, &z.target, bt), None, "{z:?} {bt:?}");
                    assert_eq!(bound(&a, output, &z.target, bt), None, "{z:?} {bt:?}");
                }
            }
        }
    }
}

/// The clock and the window are the modules that get a `Passive` zone; every module is checked, so
/// a `Passive` zone read as its module's own (the volume's mute, the clock's calendar) shows.
#[test]
fn a_passive_zone_takes_no_click_of_its_own() {
    for b in [full(), without_quick(full())] {
        for m in ModuleId::ALL {
            let t = Target::Passive(m);
            for bt in BUTTONS {
                assert_eq!(command(&b, "DP-1", &t, bt), None, "{m:?} {bt:?}");
                assert_eq!(module_popup_of(&t, bt, true), None, "{m:?} {bt:?}");
                assert_eq!(module_popup_of(&t, bt, false), None, "{m:?} {bt:?}");
                assert!(!toggles_launcher(&t, bt) && !opens_tools(&t, bt) && !toggles_dnd(&t, bt) && !timer_middle(&t, bt), "{m:?} {bt:?}");
                assert_eq!(media_control(&t, bt), None, "{m:?} {bt:?}");
                assert_eq!(bound(&b, "DP-1", &t, bt), None, "no binding: nothing");
            }
        }
    }
}

/// Every `{tab}` the bar can send is a tab the control center accepts: the five the bar opens, the
/// list `alpheus`'s `the_bars_tab_names_are_all_accepted` pins on its side.
#[test]
fn every_bar_tab_name_is_a_center_tab() {
    const CENTER_TABS: [&str; 5] = ["sound", "network", "bluetooth", "power", "diagnostics"];
    let mut seen = Vec::new();
    for m in ModuleId::ALL {
        if let Some(t) = tab(m) {
            assert!(CENTER_TABS.contains(&t), "{m:?}: {t}");
            seen.push(t);
        }
    }
    for t in CENTER_TABS {
        assert!(seen.contains(&t), "no module opens {t}");
    }
}

/// Volume, network, Bluetooth, Shield, battery and failed: the right click is the tab's, with the quick
/// panel and without.
#[test]
fn right_click_opens_the_tab_on_every_module_that_has_one() {
    for b in [full(), without_quick(full())] {
        for (m, tab) in [
            (ModuleId::Volume, "sound"),
            (ModuleId::Network, "network"),
            (ModuleId::Bluetooth, "bluetooth"),
            (ModuleId::Shield, "network"),
            (ModuleId::Battery, "power"),
            (ModuleId::Failed, "diagnostics"),
        ] {
            assert_eq!(action(&b, "eDP-1", &Target::Module(m), Button::Right), center(tab), "{m:?}");
        }
    }
}

#[test]
fn right_click_never_mutes() {
    for b in [full(), without_quick(full())] {
        for m in ModuleId::ALL {
            if let Some(ClickAction::Run(argv)) = module_action(&b, m, Button::Right) {
                assert!(!argv.as_slice().contains(&"set-mute".to_string()), "{m:?}: {argv:?}");
            }
        }
    }
}

#[test]
fn middle_click_mutes_volume_with_or_without_quick() {
    for b in [full(), without_quick(full())] {
        assert_eq!(module_action(&b, ModuleId::Volume, Button::Middle), act(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]));
    }
}

#[test]
fn shield_without_quick_opens_the_network_tab() {
    let b = without_quick(full());
    assert_eq!(action(&b, "eDP-1", &Target::Module(ModuleId::Shield), Button::Left), center("network"));
    let q = full();
    assert_eq!(action(&q, "eDP-1", &Target::Module(ModuleId::Shield), Button::Left), None, "the panel's");
}

#[test]
fn modules_without_a_tab_ignore_the_right_click() {
    for m in [ModuleId::Media, ModuleId::Privacy, ModuleId::Timer, ModuleId::Clock, ModuleId::Notifications, ModuleId::Power] {
        assert_eq!(module_action(&full(), m, Button::Right), None, "{m:?}");
    }
}

#[test]
fn quick_cell_right_opens_the_center_without_a_tab() {
    let t = Target::Module(ModuleId::Quick);
    assert_eq!(action(&full(), "eDP-1", &t, Button::Right), Some(ClickAction::Center(CenterAsk { tab: None, then: None })));
    let mut set = full();
    set.config.actions.open_tab = Some(Argv::fixed(&["my-panel", "--tab={tab}"]));
    assert_eq!(action(&set, "eDP-1", &t, Button::Right), act(&["my-panel", "--tab=home"]), "{{tab}} is home");
    for other in [Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(action(&full(), "eDP-1", &t, other), None, "{other:?}");
    }
}

#[test]
fn battery_left_click_without_quick_opens_the_power_tab() {
    let t = Target::Module(ModuleId::Battery);
    assert_eq!(module_popup_of(&t, Button::Left, false), None);
    assert_eq!(action(&without_quick(full()), "eDP-1", &t, Button::Left), center("power"));
}
