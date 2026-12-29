use super::*;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::state::bar::Bar;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::{
    bar::bar_config::BarConfig, commands::binding::Binding, commands::button_bindings::ButtonBindings, commands::verb::Verb,
};

fn bar(modules: &[ModuleId]) -> Bar {
    Bar::new(BarConfig { modules: modules.to_vec(), ..BarConfig::default() })
}

/// A grid with one cell for each module given, five columns apart.
fn grid(modules: &[ModuleId]) -> Grid {
    let mut g = Grid::empty(60);
    for (i, m) in modules.iter().enumerate() {
        let at = (i as u16) * 5;
        g.write(at, at + 3, "abc", Style::NORMAL);
        g.zone(at, at + 3, Target::Module(*m));
    }
    g
}

fn tab(name: &str) -> Click {
    Click::Action(Some(ClickAction::Center(CenterAsk { tab: Some(name.into()), then: None })))
}

#[test]
fn popup_of_a_module_not_on_the_bar_is_refused() {
    let b = bar(&[ModuleId::Clock]);
    let g = grid(&[ModuleId::Clock]);
    for v in PopupVerb::ALL {
        if v == PopupVerb::Clock {
            continue;
        }
        let e = resolve(&b, "DP-1", Some(&g), v).unwrap_err();
        assert_eq!(e, format!("the {} module is not on the bar", v.word()));
    }
    // In `modules` but with no cell drawn (the ⏻ with no row, Shield's state unknown): refused too.
    let b = bar(&[ModuleId::Clock, ModuleId::Power]);
    assert_eq!(resolve(&b, "DP-1", Some(&g), PopupVerb::Power).unwrap_err(), "the power module is not on the bar");
    // A cell the grid still holds for a module `modules` no longer lists (a reload in flight).
    let stale = grid(&[ModuleId::Media]);
    assert!(resolve(&b, "DP-1", Some(&stale), PopupVerb::Media).is_err());
    // And before any bar was painted.
    assert!(resolve(&b, "DP-1", None, PopupVerb::Clock).is_err());
}

#[test]
fn popup_volume_without_quick_asks_for_the_sound_tab() {
    let b = bar(&[ModuleId::Volume]);
    let g = grid(&[ModuleId::Volume]);
    let (click, anchor, _) = resolve(&b, "DP-1", Some(&g), PopupVerb::Volume).unwrap();
    assert_eq!(click, tab("sound"));
    assert_eq!((anchor.output.as_str(), anchor.start, anchor.end), ("DP-1", 0, 3));
}

#[test]
fn popup_battery_with_quick_opens_the_panel_on_battery() {
    // The battery's left click opens the panel on its Battery row, and the verb follows it.
    let mods = [ModuleId::Quick, ModuleId::Volume, ModuleId::Battery];
    let b = bar(&mods);
    let g = grid(&mods);
    let (click, anchor, _) = resolve(&b, "DP-1", Some(&g), PopupVerb::Volume).unwrap();
    assert_eq!(click, Click::Popup(ModulePopup::Quick));
    assert_eq!((anchor.start, anchor.end), (5, 8), "the module's own cells");
    let (click, _, target) = resolve(&b, "DP-1", Some(&g), PopupVerb::Battery).unwrap();
    assert_eq!(target, Target::Module(ModuleId::Battery));
    assert_eq!(click, Click::Popup(ModulePopup::Quick), "the battery follows its own left click");
    assert_eq!(alpheus_quick::panel::focus::focus_of(&target), alpheus_quick::panel::focus::Focus::Battery, "on the Battery row");
}

#[test]
fn each_popup_word_is_the_left_click_of_its_module() {
    let mods = [
        ModuleId::Media,
        ModuleId::Privacy,
        ModuleId::Resources,
        ModuleId::Notifications,
        ModuleId::Timer,
        ModuleId::Clock,
        ModuleId::Power,
    ];
    let b = bar(&mods);
    let g = grid(&mods);
    for (v, p) in [
        (PopupVerb::Media, ModulePopup::Media),
        (PopupVerb::Privacy, ModulePopup::Privacy),
        (PopupVerb::Resources, ModulePopup::Resources),
        (PopupVerb::Notifications, ModulePopup::Panel),
        (PopupVerb::Timer, ModulePopup::Timer),
        (PopupVerb::Clock, ModulePopup::Calendar),
        (PopupVerb::Power, ModulePopup::Power),
    ] {
        assert_eq!(resolve(&b, "DP-1", Some(&g), v).unwrap().0, Click::Popup(p), "{v:?}");
    }
}

#[test]
fn the_users_left_binding_wins_as_it_does_for_the_click() {
    let mut b = bar(&[ModuleId::Clock]);
    let left = Some(Binding::Verb(Verb::None));
    b.config.bindings.insert(ModuleId::Clock, ButtonBindings { left, ..Default::default() });
    let g = grid(&[ModuleId::Clock]);
    assert_eq!(resolve(&b, "DP-1", Some(&g), PopupVerb::Clock).unwrap().0, Click::Bound(Bound::Nothing));
}

#[test]
fn second_popup_within_250ms_is_ignored() {
    let t0 = Instant::now();
    let shown = |at| Some((ModulePopup::Media, at));
    let at = |ms| t0 + Duration::from_millis(ms);
    assert!(debounced(shown(Some(t0)), ModulePopup::Media, at(10)));
    assert!(debounced(shown(Some(t0)), ModulePopup::Media, at(249)));
    assert!(!debounced(shown(Some(t0)), ModulePopup::Media, at(250)), "a real second press closes it");
    assert!(!debounced(shown(Some(t0)), ModulePopup::Timer, at(10)), "another popup is not the same press");
    assert!(!debounced(shown(None), ModulePopup::Media, at(10)), "a click's popup is not guarded");
    assert!(!debounced(None, ModulePopup::Media, at(10)));
}
