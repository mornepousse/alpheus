//! Tests of the Shield row and detail inside the quick panel: its place, its switch, Space and Enter, the detail, the tags and their deadlines.

use super::quick::*;
use crate::layout::draw::rows;
use crate::layout::line::{Line, lines};
use crate::layout::row::{Row, shown};
use crate::layout::table::ROWS;
use crate::panel::focus::{Focus, focus_of};
use crate::panel::quick::*;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::target::Target;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::shield::shield_ask::ShieldAsk;
use std::time::{Duration, Instant};

#[test]
fn a_click_on_the_shield_module_asks_for_the_shield_focus() {
    assert_eq!(focus_of(&Target::Module(ModuleId::Shield)), Focus::Shield);
}

// ---- the Shield row ----

/// The panel at the top with the Shield row selected: the row's own keys, no detail (`Focus::Shield` opens it).
fn on_the_row(w: &World) -> Quick {
    let mut q = panel_opened_on(w, Focus::Top);
    q.selected = Row::Shield;
    q
}

fn shield_view(state: Option<bool>, can_list: bool, can_allow: bool) -> alpheus_vocab::shield::shield_view::ShieldView {
    alpheus_vocab::shield::shield_view::ShieldView { state, switching: false, failed_until: None, can_list, can_allow }
}

fn shield_world(view: alpheus_vocab::shield::shield_view::ShieldView) -> World {
    let mut w = World::full();
    w.shield = Some(view);
    w
}

#[test]
fn the_shield_row_sits_under_vpn_and_needs_shield() {
    let none = World::full();
    assert!(!shown(&none.live(), &panel_opened_on(&none, Focus::Top)).contains(&Row::Shield), "no [shield]: no row");
    let w = shield_world(shield_view(Some(false), true, true));
    let (l, q) = (w.live(), panel_opened_on(&w, Focus::Top));
    let all = shown(&l, &q);
    let at = all.iter().position(|r| *r == Row::Shield).expect("the row");
    assert_eq!(all[at + 1], Row::Mic);
    assert_eq!(ROWS[Row::Shield as usize].group, 1);
    assert_eq!(Row::Shield as usize, Row::Vpn as usize + 1, "right under the VPN row");
    assert_eq!(panel_opened_on(&w, Focus::Shield).selected, Row::Shield, "a click on the glyph selects the row");
    assert_eq!(panel_opened_on(&none, Focus::Shield).selected, Row::Volume, "no row: the first one");
}

#[test]
fn the_shield_row_draws_its_switch() {
    let text = |v: alpheus_vocab::shield::shield_view::ShieldView| {
        let w = shield_world(v);
        let (l, q) = (w.live(), on_the_row(&w));
        let at = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Shield)).unwrap();
        row_texts(&rows(&l, &q))[at].clone()
    };
    let glyph = alpheus_bar::layout::segments::glyphs::SHIELD;
    assert_eq!(text(shield_view(Some(true), true, true)), format!(" {glyph} Shield{} ON  ●", " ".repeat(17)));
    assert_eq!(text(shield_view(Some(false), true, true)), format!(" {glyph} Shield{} ○ off", " ".repeat(17)));
    assert!(text(shield_view(None, true, true)).ends_with(" ·"));
    let mut v = shield_view(Some(false), true, true);
    v.switching = true;
    assert!(text(v).ends_with(" …"), "{}", text(v));
    let mut v = shield_view(Some(false), true, true);
    v.failed_until = Some(Instant::now() + Duration::from_secs(4));
    assert!(text(v).ends_with(" failed"), "{}", text(v));
}

#[test]
fn space_on_the_shield_row_toggles_unless_held_switching_or_unknown() {
    let t = Instant::now();
    let w = shield_world(shield_view(Some(false), true, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    assert_eq!(q.key(&l, Key::Char(' '), false, t), QuickAction::Shield(ShieldAsk::Toggle));
    assert_eq!(q.key(&l, Key::Char(' '), true, t), QuickAction::Nothing, "a held Space starts one command");
    let mut v = shield_view(Some(false), true, true);
    v.switching = true;
    let w = shield_world(v);
    let (l, mut q) = (w.live(), on_the_row(&w));
    assert_eq!(q.key(&l, Key::Char(' '), false, t), QuickAction::Nothing, "while a command runs");
    let w = shield_world(shield_view(None, true, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    assert_eq!(q.key(&l, Key::Char(' '), false, t), QuickAction::Nothing, "unknown state");
}

#[test]
fn enter_on_the_shield_row_opens_its_detail_unless_blocked_is_empty() {
    let t = Instant::now();
    for key in [Key::Enter, Key::Right] {
        let w = shield_world(shield_view(Some(true), true, true));
        let (l, mut q) = (w.live(), on_the_row(&w));
        assert_eq!(q.key(&l, key, false, t), QuickAction::Redraw);
        assert!(q.shield.open && q.shield.read_wanted, "{key:?}");
        assert_eq!(lines(&l, &q)[0], Line::ShieldHeader);
    }
    let w = shield_world(shield_view(Some(true), false, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Nothing);
    assert!(!q.shield.open);
    // A left click on the row is Enter.
    let w = shield_world(shield_view(Some(true), true, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    let at = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Shield)).unwrap() as u16;
    q.press(&l, (5, at), Button::Left, t);
    assert!(q.shield.open);
}

#[test]
fn escape_in_the_shield_detail_comes_back_to_the_shield_row() {
    let t = Instant::now();
    let w = shield_world(shield_view(Some(true), true, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    q.key(&l, Key::Enter, false, t);
    assert_eq!(q.key(&l, Key::Escape, false, t), QuickAction::Redraw);
    assert!(!q.shield.open && q.selected == Row::Shield, "back on the row, the panel open");
    assert_eq!(q.key(&l, Key::Escape, false, t), QuickAction::Close, "a second Esc closes the panel");
    // The row going (the config reloaded away, say) closes the detail under it.
    q.key(&l, Key::Enter, false, t);
    let none = World::full();
    q.fit(&none.live());
    assert!(!q.shield.open);
}

#[test]
fn a_device_row_is_reached_through_the_panels_keys() {
    let t = Instant::now();
    let w = shield_world(shield_view(Some(true), true, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    q.key(&l, Key::Enter, false, t);
    q.shield.set_listing(
        &l.shield.unwrap(),
        Ok(vec![alpheus_vocab::shield::usb_device::UsbDevice { id: 7, vid_pid: "1234:5678".into(), name: "Test Stick".into() }]),
    );
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Shield(ShieldAsk::Allow(7)));
    // A repeat of Enter allows nothing.
    assert_eq!(q.key(&l, Key::Enter, true, t), QuickAction::Nothing);
}

#[test]
fn the_shield_rows_failed_tag_ends_at_its_deadline_with_a_redraw() {
    let t = Instant::now();
    let mut v = shield_view(Some(false), true, true);
    v.failed_until = Some(t + Duration::from_secs(4));
    let w = shield_world(v);
    let (l, mut q) = (w.live(), on_the_row(&w));
    q.fit(&l);
    assert_eq!(q.deadline(), Some(t + Duration::from_secs(4)));
    let d = q.due(t + Duration::from_secs(1));
    assert!(!d.redraw && !d.shield_failed);
    let d = q.due(t + Duration::from_secs(4));
    assert!(d.redraw && d.shield_failed, "the wiring clears the model's `failed`");
    assert_eq!(q.deadline(), None);
}

#[test]
fn open_shield_selects_the_row_and_opens_its_detail() {
    // What `App::shield_open_detail` does inside the panel: the row selected, its detail open and
    // one read asked.
    let w = shield_world(shield_view(Some(true), true, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    assert_eq!(q.selected, Row::Shield);
    assert_eq!(q.open_shield(&l), QuickAction::Redraw);
    assert!(q.shield.open && q.shield.read_wanted);
    assert_eq!(lines(&l, &q)[0], Line::ShieldHeader);
    // Without a listable `blocked` nothing opens.
    let w = shield_world(shield_view(Some(true), false, true));
    let (l, mut q) = (w.live(), on_the_row(&w));
    assert_eq!(q.open_shield(&l), QuickAction::Nothing);
    assert!(!q.shield.open);
}

#[test]
fn opening_the_shield_detail_closes_the_vpn_do_not_disturb_and_battery_ones_in_place() {
    let w = shield_world(shield_view(Some(true), true, true));
    let l = w.live();
    let mut q = on_the_row(&w);
    assert!(!q.other_detail_open());
    q.vpn.open = true;
    assert!(!q.other_detail_open(), "the VPN detail closes in place: no panel re-open");
    q.open_shield(&l);
    assert!(q.shield.open && !q.vpn.open, "the VPN detail closed in place");
    q.dnd.open = true;
    q.open_shield(&l);
    assert!(!q.dnd.open, "and the do-not-disturb one");
    q.battery.open = true;
    q.open_shield(&l);
    assert!(!q.battery.open, "and the battery one");
    assert!(!q.other_detail_open());
    // Orders-carrying details (Bluetooth) and Wi-Fi are the wiring's: it sees them and re-opens the panel.
    q.bt.open = true;
    assert!(q.other_detail_open());
    q.bt.open = false;
    q.wifi.open = true;
    assert!(q.other_detail_open());
}
