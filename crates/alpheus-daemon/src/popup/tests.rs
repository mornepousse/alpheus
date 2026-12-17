use super::held::MAX_KEYS_DOWN;
use super::*;

/// A key event as the compositor sends it: evdev `raw_code`, the layout's keysym and text.
fn event(raw_code: u32, keysym: u32, utf8: &str) -> KeyEvent {
    KeyEvent { time: 0, raw_code, keysym: Keysym::new(keysym), utf8: Some(utf8.into()) }
}

/// The power menu reads the top row by position: AZERTY's `&` key (evdev 2) is 1 without
/// Shift, its `ç` key (evdev 10) is 9; other popups get the typed character. The keypad's 1
/// with NumLock (evdev 79) and QWERTY's 1 arrive typed; `à` on evdev 11 (the 0 key) stays text.
#[test]
fn the_power_menu_reads_the_top_rows_digits_by_position() {
    use xkeysym::key;
    let none = Mods::default();
    let ampersand = event(2, key::ampersand, "&");
    assert_eq!(popup_key_of(&ampersand, none, true), Some(Key::Char('1')), "AZERTY's top row, no Shift");
    assert_eq!(popup_key_of(&ampersand, none, false), Some(Key::Char('&')), "another popup: the typed character");
    assert_eq!(popup_key_of(&event(10, key::ccedilla, "ç"), none, true), Some(Key::Char('9')));
    assert_eq!(popup_key_of(&event(79, key::KP_1, "1"), none, true), Some(Key::Char('1')), "the keypad with NumLock");
    assert_eq!(popup_key_of(&event(2, key::_1, "1"), none, true), Some(Key::Char('1')), "QWERTY");
    assert_eq!(popup_key_of(&event(11, key::agrave, "à"), none, true), Some(Key::Char('à')), "the 0 key is no row");
    assert_eq!(popup_key_of(&event(1, key::Escape, "\u{1b}"), none, true), Some(Key::Escape));
    // A virtual keyboard (wtype, an on-screen keyboard) numbers its keys as it likes: a named key
    // keeps its meaning and a typed digit is that digit, whatever code they came on.
    let up = KeyEvent { time: 0, raw_code: 2, keysym: Keysym::new(key::Up), utf8: None };
    assert_eq!(popup_key_of(&up, none, true), Some(Key::Up), "an arrow on code 2");
    assert_eq!(popup_key_of(&event(2, key::Return, "\r"), none, true), Some(Key::Enter), "Enter on code 2");
    assert_eq!(popup_key_of(&event(2, key::_5, "5"), none, true), Some(Key::Char('5')), "a typed 5 on code 2");
    assert_eq!(popup_key_of(&event(9, key::_1, "1"), none, true), Some(Key::Char('1')), "a typed 1 on code 9");
    // ... and a typed ASCII letter is that letter: wtype or squeekboard may put `a` on code 3, and
    // reading it as row 2 could run Log out or Lock at once. A layout's top row types punctuation
    // or accented letters (AZERTY, Bépo, Czech, programmer Dvorak), never ASCII letters.
    assert_eq!(popup_key_of(&event(3, key::a, "a"), none, true), Some(Key::Char('a')), "a typed a on code 3");
    assert_eq!(popup_key_of(&event(10, key::Z, "Z"), none, true), Some(Key::Char('Z')), "a typed Z on code 10");
    assert_eq!(popup_key_of(&event(4, key::_0, "0"), none, true), Some(Key::Char('0')), "a typed 0 on code 4");
    assert_eq!(popup_key_of(&event(3, key::eacute, "é"), none, true), Some(Key::Char('2')), "AZERTY's é is 2");
    assert_eq!(popup_key_of(&event(5, key::scaron, "š"), none, true), Some(Key::Char('4')), "Czech's š is 4");
    let ctrl = Mods { ctrl: true, ..none };
    assert_eq!(popup_key_of(&ampersand, ctrl, true), None, "Ctrl+&: no digit, as no character");
}

/// Which hooks run at a close hang on this map: every module body names its popup.
#[test]
fn every_module_body_names_its_popup_and_the_others_none() {
    use crate::clock::LocalTime;
    use crate::config::{NotificationsConfig, QuickConfig};
    use crate::features::calendar::Calendar;
    use crate::features::media::Players;
    use crate::features::notify::Center;
    use crate::features::quick::Live;
    let today = LocalTime { year: 2026, month: 10, day: 5, weekday: 1, hour: 9, minute: 30, second: 0 };
    let config = QuickConfig::default();
    let live = Live {
        sound: None,
        dnd: None,
        dnd_end: None,
        profile: None,
        config: &config,
        bluetooth: None,
        shield: None,
        battery: None,
        night: None,
        session_builtins: true,
        charge_limit: None,
        portal: Default::default(),
    };
    let center = Center::new(&NotificationsConfig::default(), false);
    let bodies = [
        (PopupBody::Calendar(Calendar::new(&today, 1, false)), Some(ModulePopup::Calendar)),
        (PopupBody::Media(MediaPopup::new(&Players::default())), Some(ModulePopup::Media)),
        (PopupBody::Panel(Panel::new(&center, None, 40)), Some(ModulePopup::Panel)),
        (
            PopupBody::Quick(Box::new(Quick::new(crate::features::quick::Focus::Top, &live, Vec::new(), None, [None; 2], 40))),
            Some(ModulePopup::Quick),
        ),
        (PopupBody::Power(Power::new(&crate::config::BarConfig::default()).unwrap()), Some(ModulePopup::Power)),
        (PopupBody::Privacy, Some(ModulePopup::Privacy)),
        (PopupBody::Resources(ResourcesPopup::default()), Some(ModulePopup::Resources)),
        (PopupBody::Timer(TimerPopup::new(10, &crate::features::timer::Timer::Idle { done: false })), Some(ModulePopup::Timer)),
        (PopupBody::Menu(Menu::new()), None),
        (PopupBody::Tooltip("x".into()), None),
    ];
    for (body, popup) in bodies {
        assert_eq!(body.module_popup(), popup);
    }
}

#[test]
fn only_a_left_press_on_the_clock_toggles_its_popup() {
    use crate::config::ModuleId;
    use crate::grid::Target;
    let clock = Target::Module(ModuleId::Clock);
    assert_eq!(ModulePopup::of(&clock, Button::Left, false), Some(ModulePopup::Calendar));
    for b in [Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(ModulePopup::of(&clock, b, false), None, "{b:?}");
    }
    assert_eq!(ModulePopup::of(&Target::Module(ModuleId::Volume), Button::Left, false), None);
    assert_eq!(PopupBody::Tooltip("x".into()).module_popup(), None, "a tooltip belongs to no module");
    // The media module's left press toggles its own popup; its middle button and
    // wheel are controls, never a popup.
    let media = Target::Module(ModuleId::Media);
    assert_eq!(ModulePopup::of(&media, Button::Left, false), Some(ModulePopup::Media));
    for b in [Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(ModulePopup::of(&media, b, false), None, "{b:?}");
    }
    let body = PopupBody::Media(MediaPopup { selected: 0, button: 1, chosen: None });
    assert_eq!(body.module_popup(), Some(ModulePopup::Media), "a second press on the module only closes it");
}

/// With the module, a left press on the volume, the network or Bluetooth
/// toggles the panel (one popup for the three); the right press is the TUI tab's;
/// the battery keeps its click.
#[test]
fn a_left_press_on_volume_network_or_bluetooth_toggles_the_quick_panel() {
    use crate::config::ModuleId;
    use crate::grid::Target;
    for m in [ModuleId::Volume, ModuleId::Network, ModuleId::Bluetooth] {
        let t = Target::Module(m);
        assert_eq!(ModulePopup::of(&t, Button::Left, true), Some(ModulePopup::Quick), "{m:?}");
        assert_eq!(ModulePopup::of(&t, Button::Left, false), None, "{m:?}: without the module, today's click");
        assert_eq!(ModulePopup::of(&t, Button::Right, true), None, "{m:?}");
    }
    assert_eq!(ModulePopup::of(&Target::Module(ModuleId::Battery), Button::Left, true), None, "the battery keeps its click");
}

/// A left press on the power button toggles its menu, with or without the quick
/// module; the other buttons do nothing; a second press on it only closes the menu.
#[test]
fn a_left_press_on_the_power_button_toggles_its_menu() {
    use crate::config::{BarConfig, ModuleId};
    use crate::grid::Target;
    let power = Target::Module(ModuleId::Power);
    for quick in [false, true] {
        assert_eq!(ModulePopup::of(&power, Button::Left, quick), Some(ModulePopup::Power), "quick: {quick}");
        for b in [Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
            assert_eq!(ModulePopup::of(&power, b, quick), None, "{b:?}");
        }
    }
    let body = PopupBody::Power(Power::new(&BarConfig::default()).expect("the default entries"));
    assert_eq!(body.module_popup(), Some(ModulePopup::Power), "a second press on ⏻ only closes it");
}

/// A left press on the privacy module toggles its popup; the middle click
/// mutes the source (actions.rs), the other buttons do nothing here.
#[test]
fn a_left_press_on_the_privacy_module_toggles_its_popup() {
    use crate::config::ModuleId;
    use crate::grid::Target;
    let privacy = Target::Module(ModuleId::Privacy);
    for quick in [false, true] {
        assert_eq!(ModulePopup::of(&privacy, Button::Left, quick), Some(ModulePopup::Privacy), "quick: {quick}");
        for b in [Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
            assert_eq!(ModulePopup::of(&privacy, b, quick), None, "{b:?}");
        }
    }
    assert_eq!(PopupBody::Privacy.module_popup(), Some(ModulePopup::Privacy), "a second press only closes it");
}

/// A left press on the timer chip toggles its popup, with or without the quick
/// module; the middle click is the chip's own (pause or resume), the others do nothing.
#[test]
fn a_left_press_on_the_timer_chip_toggles_its_popup() {
    use crate::config::ModuleId;
    use crate::grid::Target;
    let timer = Target::Module(ModuleId::Timer);
    for quick in [false, true] {
        assert_eq!(ModulePopup::of(&timer, Button::Left, quick), Some(ModulePopup::Timer), "quick: {quick}");
        for b in [Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
            assert_eq!(ModulePopup::of(&timer, b, quick), None, "{b:?}");
        }
    }
}

/// Every variant with the row it must have. The `match` is exhaustive: a variant added to
/// `ModulePopup` stops this file compiling until it is listed here, and listed, its row must exist.
macro_rules! rows {
    ($($variant:ident => $index:expr),* $(,)?) => {
        #[allow(dead_code)]
        fn row_of(p: ModulePopup) -> usize {
            match p {
                $(ModulePopup::$variant => $index),*
            }
        }
        const LISTED: &[(ModulePopup, usize)] = &[$((ModulePopup::$variant, $index)),*];
    };
}

rows! { Calendar => 0, Media => 1, Panel => 2, Quick => 3, Power => 4, Privacy => 5, Resources => 6, Timer => 7 }

/// `POPUPS` is indexed by `ModulePopup as usize`: one row per variant, in variant order.
#[test]
fn one_popup_row_per_variant_in_variant_order() {
    for &(p, i) in LISTED {
        assert_eq!(p as usize, i, "{p:?}'s discriminant is not its row");
        assert_eq!(POPUPS.get(i).map(|r| r.kind), Some(p), "{p:?} has no row at {i}");
        assert_eq!(p.ops().kind, p, "{p:?}");
    }
    assert_eq!(LISTED.len(), POPUPS.len(), "a row for no variant, or a variant for no row");
    for (i, row) in POPUPS.iter().enumerate() {
        assert_eq!(row.kind as usize, i, "{:?} is not at its own index", row.kind);
    }
}

fn under(output: &str, start: u16, end: u16) -> Anchor {
    Anchor { output: output.into(), start, end }
}

/// A frame as the first font of the workstation measures it at scale 1 (8.25 px cells, 22 px
/// rows), written out so the geometry below is plain arithmetic.
fn frame1() -> Frame {
    Frame { side: 4, top: 7, bottom: 6, stroke: 1, radius: 6 }
}

#[test]
fn placement_under_the_icon_cells() {
    // An icon at cells 40..41, 8.25 px cells, 22 px rows: the rect is that cell, the popup
    // 20 × 8 cells and its frame hangs below the bar.
    let size = box_size(20, 8, 8.25, 22, 1, &frame1());
    assert_eq!(size, (173, 189), "165 + 2 × 4 px, 176 + 7 + 6 px");
    let p = placement(&under("HDMI-A-1", 40, 41), size, 8.25, 22);
    assert_eq!(p, Placement { anchor_x: 330, anchor_width: 9, bar_height: 22, width: 173, height: 189 });
    let p = placement(&under("HDMI-A-1", 10, 13), (187, 240), 8.125, 24);
    assert_eq!((p.anchor_x, p.anchor_width), (81, 25), "floor the left edge, ceil the right: the cells are covered");
    assert_eq!((p.width, p.height), (187, 240), "the size is the caller's, never recomputed here");
    let p = placement(&under("HDMI-A-1", 7, 8), (1, 1), 8.125, 22);
    assert_eq!((p.anchor_x, p.anchor_width), (56, 9), "56.875 px: the rect starts on the cell's first pixel");
}

#[test]
fn placement_at_scale_2() {
    // popup_open's conversion: the physical advance at scale 2 (16.5 px) is 8.25 logical px,
    // so the popup takes the same logical place and size as at scale 1 — never twice as wide.
    assert_eq!(logical_advance(16.5, 2), 8.25);
    assert_eq!(logical_advance(8.25, 0), 8.25, "scale 0 treated as 1");
    let frame2 = Frame { side: 8, top: 14, bottom: 12, stroke: 2, radius: 12 };
    let one = placement(&under("eDP-1", 40, 41), box_size(20, 8, 8.25, 22, 1, &frame1()), logical_advance(8.25, 1), 22);
    let two = placement(&under("eDP-1", 40, 41), box_size(20, 8, 16.5, 44, 2, &frame2), logical_advance(16.5, 2), 22);
    assert_eq!(one, two);
    assert_eq!((two.anchor_x, two.width), (330, 173), "logical px, not the physical 660 and 346");
}

#[test]
fn placement_near_the_right_edge_keeps_the_anchor() {
    // The last cell of a 160-cell bar: the rect stays the icon's (the compositor slides the
    // popup back inside, slide-x), never moved here.
    let p = placement(&under("HDMI-A-1", 159, 160), (248, 100), 8.0, 22);
    assert_eq!((p.anchor_x, p.anchor_width), (1272, 8));
    assert_eq!(p.width, 248);
    let empty = placement(&under("HDMI-A-1", 5, 5), (1, 1), 8.0, 22);
    assert_eq!(empty.anchor_width, 8, "an empty span still anchors on one cell");
}

#[test]
fn keys_go_to_the_launcher_first() {
    assert_eq!(key_to(true, false, true), KeyTo::Launcher);
    assert_eq!(key_to(true, false, false), KeyTo::Launcher);
    assert_eq!(key_to(false, false, true), KeyTo::Popup);
    assert_eq!(key_to(false, false, false), KeyTo::Nobody, "a tooltip, or nothing open: the key goes nowhere");
    // Quick notes: the pad after the launcher (never open together), before a popup.
    assert_eq!(key_to(false, true, false), KeyTo::Notes);
    assert_eq!(key_to(false, true, true), KeyTo::Notes, "the pad takes the keys over a popup");
    assert_eq!(key_to(true, true, false), KeyTo::Launcher);
}

#[test]
fn hyprland_is_told_by_its_own_globals() {
    assert!(is_hyprland(["wl_compositor", "hyprland_focus_grab_manager_v1", "xdg_wm_base"].into_iter()));
    assert!(!is_hyprland(["wl_compositor", "zwlr_layer_shell_v1", "xdg_wm_base"].into_iter()), "sway");
    assert!(!is_hyprland(std::iter::empty()));
}

#[test]
fn the_bar_goes_exclusive_during_a_grab_except_on_hyprland() {
    assert!(bar_exclusive_during_grab(false), "sway, niri: the popup gets the keyboard through the bar");
    assert!(!bar_exclusive_during_grab(true), "Hyprland: Exclusive would make every click in the menu end it");
}

/// A popup closed by a key press (Escape, Enter on an entry) must not release the keyboard
/// while that key is down: SCTK's repeat timer stops only on its release or a leave, and on
/// sway or niri the focused surface is the bar's own, which never dies — released early, the
/// key repeated at the compositor's rate forever.
#[test]
fn the_keyboard_goes_only_once_its_keys_are_up() {
    const SHIFT: u32 = 42;
    const ESCAPE: u32 = 1;
    let mut k = KeysDown::default();
    assert_eq!(release_decision(false, &k, true), Release::Now, "nothing down");
    // Shift already held when the grab gives the bar the keyboard: `enter` lists it.
    k.entered(&[SHIFT]);
    assert_eq!(release_decision(false, &k, true), Release::Defer, "Shift, held since before the keyboard came, counts");
    k.pressed(ESCAPE); // closes the popup
    assert_eq!(release_decision(true, &k, true), Release::Keep, "still wanted: the launcher or a grabbing popup");
    assert_eq!(release_decision(false, &k, true), Release::Defer, "Escape and Shift down");
    k.released(SHIFT);
    assert_eq!(release_decision(false, &k, true), Release::Defer, "Shift up, Escape still down: its repeat still runs");
    k.released(ESCAPE);
    assert_eq!(release_decision(false, &k, true), Release::Now, "every key up");
    k.released(ESCAPE);
    k.released(SHIFT);
    assert!(!k.any(), "a release of a key not down changes nothing");
    // A press seen twice (a missed release) is still one key: one release clears it.
    k.pressed(ESCAPE);
    k.pressed(ESCAPE);
    k.released(ESCAPE);
    assert!(!k.any());
    // The focused surface is gone (the launcher's box, a popup on Hyprland): SCTK's repeat
    // stops by itself, and neither the key-up nor a leave may ever come to us.
    k.pressed(ESCAPE);
    assert_eq!(release_decision(false, &k, false), Release::Now, "a dead focus never defers");
    // A leave ends every repeat: nothing counts as down.
    k.clear();
    assert!(!k.any());
    assert_eq!(release_decision(false, &k, true), Release::Now);
    // A release deferred on a live focus goes once that focus dies (the bar's surface removed
    // with its output mid-Escape on sway: no key-up nor leave may come to it any more).
    k.pressed(ESCAPE);
    assert_eq!(release_decision(false, &k, true), Release::Defer);
    assert_eq!(release_decision(false, &k, false), Release::Now, "its focus gone: released");
    k.clear();
    // Bounded: a flood of presses keeps at most MAX_KEYS_DOWN codes.
    (0..1000).for_each(|c| k.pressed(c));
    assert_eq!(k.len(), MAX_KEYS_DOWN);
    // Full: a new press drops the oldest code, never the new key (its release must still be
    // waited for, or its repeat runs on).
    k.clear();
    (0..MAX_KEYS_DOWN as u32).for_each(|c| k.pressed(c));
    k.pressed(ESCAPE + 100);
    (0..MAX_KEYS_DOWN as u32).for_each(|c| k.released(c));
    assert!(k.any(), "the newest key is still down");
    assert_eq!(release_decision(false, &k, true), Release::Defer);
    k.released(ESCAPE + 100);
    assert!(!k.any());
    k.entered(&[SHIFT, SHIFT]);
    assert_eq!(k.len(), 1, "enter starts afresh, each key once");
}

#[test]
fn close_reasons_have_texts() {
    use PopupClose::*;
    let all = [
        Escape,
        OutsideClick,
        Dismissed,
        Activated,
        OutputGone,
        Replaced,
        ItemGone,
        Timeout,
        MenuMoved,
        Launcher,
        HoverEnded,
        PlayerGone,
        NothingCaptured,
        Error,
    ];
    assert_eq!(
        all.map(PopupClose::text),
        [
            "escape",
            "outside click",
            "dismissed",
            "activated",
            "output gone",
            "replaced",
            "item gone",
            "timeout",
            "menu moved",
            "launcher",
            "hover ended",
            "player gone",
            "nothing captured",
            "error"
        ]
    );
}

/// A grabbing popup reads Shift+Enter as Enter (only the launcher's symbol rows tell them apart),
/// and Ctrl+C, which no popup binds, as nothing.
#[test]
fn a_popup_reads_shift_enter_as_enter() {
    use xkeysym::key;
    let shift = Mods { shift: true, ..Mods::default() };
    assert_eq!(popup_key_of(&event(28, key::Return, "\r"), shift, false), Some(Key::Enter));
    assert_eq!(popup_key_of(&event(28, key::Return, "\r"), shift, true), Some(Key::Enter));
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    assert_eq!(popup_key_of(&event(46, key::c, "\u{3}"), ctrl, false), None);
}
