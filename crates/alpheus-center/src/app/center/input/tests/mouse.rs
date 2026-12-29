//! Tests of the mouse (`mouse.rs`): the screen is drawn at 80 by 24, then events are sent onto
//! the regions that drawing recorded.

use crate::app::center::App;
use crate::app::center::tabs::displays::PanelField;
use crate::app::center::testing::*;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::slider_id::SliderId;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use crate::state::overlay::palette::Palette;
use crate::state::tab::Tab;
use crate::ui::hit::Target;
use crate::ui::testing::draw;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::sound::node_ref::NodeRef;
use ratatui::crossterm::event::KeyModifiers;
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use std::time::Instant;

fn ev(kind: MouseEventKind, x: u16, y: u16) -> MouseEvent {
    MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE }
}
/// Renders the screen then sends the event onto the rendered regions.
fn send(a: &mut App, kind: MouseEventKind, x: u16, y: u16) {
    let (_, hits) = draw(a, 80, 24);
    a.on_mouse(ev(kind, x, y), &hits, Instant::now());
}
fn click(a: &mut App, x: u16, y: u16) {
    send(a, MouseEventKind::Down(MouseButton::Left), x, y);
}
fn center(a: &App, t: Target) -> (u16, u16) {
    let r = draw(a, 80, 24).1.find(t).unwrap_or_else(|| panic!("{t:?} missing"));
    (r.x + r.width / 2, r.y)
}

#[test]
fn click_on_a_tab() {
    let mut a = ready_app();
    let (x, y) = center(&a, Target::Tab(Tab::Bluetooth));
    click(&mut a, x, y);
    assert_eq!(a.tab, Tab::Bluetooth);
}

#[test]
fn click_on_a_toggle() {
    let mut a = ready_app();
    let (x, y) = center(&a, Target::Item(4)); // Do not disturb
    click(&mut a, x, y);
    assert_eq!(a.focus, 4);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetDnd(true))]);
}

#[test]
fn click_and_drag_on_a_slider() {
    let mut a = ready_app();
    let bar = draw(&a, 80, 24).1.find(Target::Slider { item: 0 }).unwrap();
    click(&mut a, bar.x, bar.y);
    assert_eq!(a.slider_value(SliderId::Volume), Some(0));
    send(&mut a, MouseEventKind::Drag(MouseButton::Left), bar.right() + 10, 7);
    assert_eq!(a.slider_value(SliderId::Volume), Some(100), "follows the mouse past the bar");
    send(&mut a, MouseEventKind::Up(MouseButton::Left), 0, 0);
    send(&mut a, MouseEventKind::Drag(MouseButton::Left), bar.x, bar.y);
    assert_eq!(a.slider_value(SliderId::Volume), Some(100), "drag finished");
    assert_eq!(
        a.take_requests(),
        vec![Request::Do(Op::SetVolume(NodeRef::DefaultSink, 0)), Request::Do(Op::SetVolume(NodeRef::DefaultSink, 100)),]
    );
}

#[test]
fn brightness_stays_above_zero_with_the_mouse() {
    let mut a = ready_app();
    let bar = draw(&a, 80, 24).1.find(Target::Slider { item: 1 }).unwrap();
    click(&mut a, bar.x, bar.y);
    assert_eq!(a.slider_value(SliderId::Brightness), Some(1));
}

#[test]
fn the_wheel_moves_the_selection() {
    let mut a = ready_app();
    let (x, y) = center(&a, Target::Slider { item: 1 });
    send(&mut a, MouseEventKind::ScrollUp, x, y);
    assert_eq!(a.slider_value(SliderId::Brightness), Some(25));
    assert_eq!(a.focus, 1);
    send(&mut a, MouseEventKind::ScrollDown, 5, 10); // off the slider: scrolls focus
    assert_eq!(a.focus, 2);
}

#[test]
fn click_on_an_output_and_on_a_profile() {
    let mut a = ready_app();
    let (x, y) = center(&a, Target::ProfileOption(0));
    click(&mut a, x, y);
    assert_eq!(a.data.profiles.ready().unwrap().active, "performance");
    assert_eq!(a.focus, 6);
    a.go_tab(Tab::Sound, Instant::now());
    a.take_requests();
    let r = draw(&a, 80, 24).1.find(Target::Item(0)).unwrap();
    click(&mut a, r.x + 3, r.y); // on the name, not on the bar
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetDefault(64))]);
}

#[test]
fn confirmation_with_the_mouse() {
    let mut a = ready_app();
    a.overlay = Overlay::Confirm(Confirm { action: Asked::Session(PowerAction::Reboot), yes_focused: false });
    click(&mut a, 0, 23); // outside: the confirmation stays
    assert!(matches!(a.overlay, Overlay::Confirm(_)));
    let (x, y) = center(&a, Target::Tab(Tab::Sound));
    click(&mut a, x, y); // a tab under the overlay doesn't respond
    assert_eq!(a.tab, Tab::Home);
    let (x, y) = center(&a, Target::ConfirmYes);
    click(&mut a, x, y);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::Power(PowerAction::Reboot))]);
}

// ── Displays tab ─────────────────────────────────────────────────

use crate::app::center::tabs::displays::keep::Keep;
use crate::run::worker::update::Update;
use crate::state::item::Item;

fn displays_tab() -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Displays, Instant::now());
    a.take_requests();
    a
}

#[test]
fn click_on_a_display_profile() {
    let mut a = displays_tab();
    let (x, y) = center(&a, Target::DisplayProfile(1));
    click(&mut a, x, y);
    assert_eq!(a.displays.trial.as_ref().map(|t| t.title.as_str()), Some("Profile \"Bureau\""));
    assert!(matches!(a.overlay, Overlay::Keep(_)));
}

#[test]
fn click_on_an_output_s_switch() {
    let mut a = displays_tab();
    let (x, y) = center(&a, Target::OutputToggle(3)); // Bravo
    click(&mut a, x, y);
    assert_eq!(a.focused(), Some(Item::Output("HDMI-A-1".into())));
    assert_eq!(a.displays.trial.as_ref().unwrap().title, "Bravo disabled");
}

#[test]
fn keep_with_the_mouse() {
    let mut a = displays_tab();
    a.toggle_output("HDMI-A-1", Instant::now());
    let Some(Request::Do(op)) = a.take_requests().into_iter().next() else { panic!() };
    a.on_update(Update::Done(op, Ok(())), Instant::now());
    click(&mut a, 0, 23); // outside: the dialog stays
    assert_eq!(a.overlay, Overlay::Keep(Keep::default()));
    let (x, y) = center(&a, Target::ConfirmYes);
    click(&mut a, x, y);
    assert_eq!((a.overlay.clone(), a.displays.trial.clone()), (Overlay::None, None));
}

#[test]
fn panel_with_the_mouse() {
    let mut a = displays_tab();
    let r = draw(&a, 80, 24).1.find(Target::Item(1)).unwrap();
    click(&mut a, r.x + 3, r.y); // panel row: opens the panel
    assert!(matches!(a.overlay, Overlay::Panel(_)));
    let (x, y) = center(&a, Target::PanelStep { field: PanelField::Scale, dir: 1 });
    click(&mut a, x, y);
    let Overlay::Panel(p) = &a.overlay else { panic!() };
    assert_eq!((p.field, p.scale), (PanelField::Scale, alpheus_ipc::displays::scale::Scale(1250)));
    let (x, y) = center(&a, Target::PanelApply);
    click(&mut a, x, y);
    assert!(matches!(a.overlay, Overlay::Keep(_)));
    let mut a = displays_tab();
    a.open_panel("eDP-1", Instant::now());
    click(&mut a, 0, 23); // outside: the panel closes
    assert_eq!(a.overlay, Overlay::None);
}

#[test]
fn palette_with_the_mouse() {
    let mut a = ready_app();
    a.overlay = Overlay::Palette(Palette { query: "wifi".into(), selected: 0 });
    let (x, y) = center(&a, Target::PaletteEntry(0));
    click(&mut a, x, y);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetWifi(false))]);
    a.overlay = Overlay::Palette(Palette::default());
    send(&mut a, MouseEventKind::ScrollDown, 40, 12);
    assert_eq!(a.overlay, Overlay::Palette(Palette { query: String::new(), selected: 1 }));
    click(&mut a, 0, 23); // outside: closes
    assert_eq!(a.overlay, Overlay::None);
}

// ── Appearance tab ───────────────────────────────────────────────

use crate::app::center::tabs::appearance::focus::Focus;
use crate::app::center::tabs::appearance::tests::appearance::open;
use alpheus_common::theme::settings::mode_setting::ModeSetting;

#[test]
fn a_click_on_a_theme_selects_it_and_writes_nothing_a_second_click_applies() {
    let (mut a, dir) = open("mouse-theme", &[]);
    let (x, y) = center(&a, Target::AppearanceTheme(3));
    click(&mut a, x, y);
    assert_eq!(a.appearance.cursor, 3);
    assert!(!dir.join("theme.toml").exists(), "a first click only selects");
    assert_eq!(a.appearance.applied, Some(1));
    click(&mut a, x, y);
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"tokyo-night\"\n");
    assert_eq!(a.appearance.applied, Some(3));
}

#[test]
fn a_click_on_a_mode_applies_it() {
    let (mut a, dir) = open("mouse-mode", &[("theme.toml", "theme = \"nord\"\n")]);
    let (x, y) = center(&a, Target::AppearanceMode(ModeSetting::Light));
    click(&mut a, x, y);
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"nord\"\nmode = \"light\"\n");
    assert!(a.appearance.focus == Focus::Mode && a.appearance.applied_mode == ModeSetting::Light);
}

#[test]
fn a_click_on_a_module_colours_value_applies_it() {
    use alpheus_common::theme::settings::module_colors::ModuleColors;
    let (mut a, dir) = open("mouse-colors", &[("theme.toml", "theme = \"nord\"\n")]);
    let (x, y) = center(&a, Target::AppearanceColors(ModuleColors::Full));
    click(&mut a, x, y);
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"nord\"\nmodule_colors = \"full\"\n");
    assert!(a.appearance.focus == Focus::Colors);
    assert_eq!(a.appearance.applied_module_colors, ModuleColors::Full);
}

#[test]
fn a_click_on_a_style_applies_it() {
    use alpheus_common::theme::settings::style::BarStyle;
    let (mut a, dir) = open("mouse-style", &[("theme.toml", "theme = \"nord\"\n")]);
    let (x, y) = center(&a, Target::AppearanceStyle(BarStyle::Powerline));
    click(&mut a, x, y);
    assert_eq!(std::fs::read_to_string(dir.join("theme.toml")).unwrap(), "theme = \"nord\"\nstyle = \"powerline\"\n");
    assert!(a.appearance.focus == Focus::Style);
    assert_eq!(a.appearance.applied_style, BarStyle::Powerline);
}

#[test]
fn a_click_on_any_chip_applies_it() {
    use alpheus_common::theme::settings::style::BarStyle;
    let (mut a, dir) = open("mouse-every-style", &[("theme.toml", "theme = \"nord\"\n")]);
    // Every chip is reachable at 80×24 (`center` draws that), the last of each family included.
    for style in BarStyle::ALL {
        let (x, y) = center(&a, Target::AppearanceStyle(style));
        click(&mut a, x, y);
        assert_eq!(a.appearance.applied_style, style, "{style:?}");
        let text = std::fs::read_to_string(dir.join("theme.toml")).unwrap();
        assert!(text.contains(&format!("style = \"{}\"", style.name())), "{style:?}: {text}");
    }
}

#[test]
fn the_tabs_bar_reaches_the_appearance_tab() {
    let mut a = ready_app();
    let (x, y) = center(&a, Target::Tab(Tab::Appearance));
    click(&mut a, x, y);
    assert_eq!(a.tab, Tab::Appearance);
    assert_eq!(a.appearance.entries.len(), 16, "opened by the click");
}
