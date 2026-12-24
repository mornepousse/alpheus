//! Tests of the Bluetooth row and detail inside the quick panel: opening it, following the D-Bus view, a call asked once, the code and forget questions, the deadlines.

use super::quick::*;
use crate::layout::draw::rows;
use crate::layout::line::{Line, lines};
use crate::layout::row::{Row, shown};
use crate::panel::due::Due;
use crate::panel::focus::Focus;
use crate::panel::question::Question;
use crate::panel::quick::*;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::launch::{
    confirm::{CONFIRM, CONFIRM_AFTER},
    session::Session,
};
use alpheus_bar::layout::segments::glyphs::BLUETOOTH_CONNECTED;
use alpheus_sources::bluetooth::act::act_error::ActError;
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_scope::BtScope;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// A click on the Bluetooth module, or `--quick bluetooth`, opens its
/// detail; Enter on the row too, Escape goes back to the row.
#[test]
fn focus_bluetooth_opens_the_detail() {
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![BtDevice { name: "CasqueBT".into(), battery: Some(80) }] });
    let q = panel_opened_on(&w, Focus::Bluetooth);
    assert!(q.bt.open);
    assert_eq!(q.selected, Row::Bluetooth);
    assert_eq!(lines(&w.live(), &q)[..2], [Line::BtHeader, Line::Separator]);
    assert_eq!(q.bt.scope(true), BtScope::Detail);
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    assert_eq!(shown(&l, &q), [Row::Volume, Row::Brightness, Row::Bluetooth, Row::Mic, Row::Dnd, Row::Profile, Row::Session]);
    assert_eq!(row_texts(&rows(&l, &q))[3], format!(" {BLUETOOTH_CONNECTED} Bluetooth{}CasqueBT ›", " ".repeat(11)));
    q.selected = Row::Bluetooth;
    let t = Instant::now();
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Redraw, "no view read yet: no discovery");
    assert!(q.bt.open);
    assert_eq!(q.key(&l, Key::Escape, false, t), QuickAction::Redraw);
    assert!(!q.bt.open);
    assert_eq!(q.selected, Row::Bluetooth, "back on its row");
    w.bluetooth = Some(BtState::Absent);
    let q = panel_opened_on(&w, Focus::Bluetooth);
    assert!(!q.bt.open, "no Bluetooth row: nothing opens");
    assert_eq!(q.selected, Row::Volume, "the first row");
}

/// The D-Bus thread's view while the detail is open: discovery, BlueZ lost, the row gone.
#[test]
fn the_bluetooth_detail_follows_its_view() {
    use crate::details::bt::order::BtOrder;
    use alpheus_sources::bluetooth::act::act_call::ActCall;
    use alpheus_sources::bluetooth::bt_adapter::BtAdapter;
    use alpheus_sources::bluetooth::bt_entry::BtEntry;
    use alpheus_sources::bluetooth::bt_kind::BtKind;
    use alpheus_sources::bluetooth::bt_view::BtView;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let adapter = "/org/bluez/hci0";
    let view = || BtView {
        adapter: Some(BtAdapter { path: adapter.into(), powered: true, blocked: false }),
        paired: vec![BtEntry {
            path: "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_01".into(),
            label: "CasqueBT".into(),
            kind: BtKind::Headset,
            paired: true,
            trusted: true,
            connected: false,
        }],
        nearby: vec![],
    };
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    assert_eq!(
        q.follow_bt(&w.live(), Some(view()), t),
        QuickAction::Bluetooth(vec![BtOrder::Call(ActCall::StartDiscovery { adapter: adapter.into() })])
    );
    assert!(q.bt.is_selected(Line::BtDevice(0), &q.bt.devices()), "the first device");
    assert_eq!(q.follow_bt(&w.live(), None, t), QuickAction::Redraw, "BlueZ lost: its orders dropped");
    assert!(!q.bt.open);
    assert_eq!(q.selected, Row::Bluetooth, "back on the row");
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    q.follow_bt(&w.live(), Some(view()), t);
    w.bluetooth = Some(BtState::Absent);
    q.fit(&w.live());
    assert!(!q.bt.open, "the row gone: the detail closes");
    assert_eq!(q.selected, Row::Mic, "the next row down");
}

/// A Bluetooth view with ClavierBT paired, and Keyboard-Test nearby.
fn clavier_view() -> BtView {
    use alpheus_sources::bluetooth::bt_adapter::BtAdapter;
    use alpheus_sources::bluetooth::bt_entry::BtEntry;
    use alpheus_sources::bluetooth::bt_kind::BtKind;
    let entry = |n: u8, label: &str, paired: bool| BtEntry {
        path: format!("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_{n:02X}"),
        label: label.into(),
        kind: BtKind::Keyboard,
        paired,
        trusted: paired,
        connected: false,
    };
    BtView {
        adapter: Some(BtAdapter { path: "/org/bluez/hci0".into(), powered: true, blocked: false }),
        paired: vec![entry(2, "ClavierBT", true)],
        nearby: vec![entry(3, "Keyboard-Test", false)],
    }
}

/// A double Enter (or a held one) on a device makes one call.
#[test]
fn a_double_enter_on_a_device_calls_once() {
    use crate::details::bt::order::BtOrder;
    use alpheus_sources::bluetooth::act::act_call::ActCall;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    q.follow_bt(&w.live(), Some(clavier_view()), t);
    let l = w.live();
    let connect = ActCall::Connect { device: "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02".into() };
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Bluetooth(vec![BtOrder::Call(connect)]));
    assert_eq!(q.key(&l, Key::Enter, true, t), QuickAction::Nothing, "auto-repeat");
    assert_eq!(q.key(&l, Key::Enter, false, t + Duration::from_millis(50)), QuickAction::Nothing, "during …");
}

/// A held arrow while a code question shows repeats into nothing: the question that just
/// arrived is never rejected by a key pressed before it.
#[test]
fn a_held_key_never_answers_a_code_question() {
    use crate::details::bt::code::Code;
    use crate::details::bt::order::BtOrder;
    use alpheus_sources::bluetooth::act::act_call::ActCall;
    use alpheus_sources::bluetooth::act::agent_id::AgentId;
    use alpheus_sources::bluetooth::act::agent_reply::AgentReply;
    use alpheus_sources::bluetooth::act::agent_request::AgentRequest;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    q.follow_bt(&w.live(), Some(clavier_view()), t);
    let l = w.live();
    let pairing = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_03".to_string();
    q.key(&l, Key::Down, false, t);
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Bluetooth(vec![BtOrder::Call(ActCall::Pair { device: pairing.clone() })]));
    let id = AgentId(4);
    q.bt_agent(id, AgentRequest::RequestConfirmation { device: pairing.clone(), passkey: 482_913 }, t);
    for k in [Key::Down, Key::Up, Key::Left, Key::Right] {
        assert_eq!(q.key(&l, k, true, t), QuickAction::Nothing, "{k:?} held");
    }
    assert!(matches!(q.bt.code, Some(Code::Question { .. })), "still asked");
    assert_eq!(
        q.key(&l, Key::Down, false, t),
        QuickAction::Bluetooth(vec![BtOrder::Reply(id, AgentReply::Rejected), BtOrder::Forget(ActCall::Pair { device: pairing })]),
        "a fresh press still answers no"
    );
}

/// A code question cancels a pending `Forget?`; leaving drops it too.
#[test]
fn the_question_cancels_forget() {
    use crate::details::bt::order::BtOrder;
    use alpheus_sources::bluetooth::act::act_call::ActCall;
    use alpheus_sources::bluetooth::act::agent_id::AgentId;
    use alpheus_sources::bluetooth::act::agent_reply::AgentReply;
    use alpheus_sources::bluetooth::act::agent_request::AgentRequest;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    q.follow_bt(&w.live(), Some(clavier_view()), t);
    let l = w.live();
    let pairing = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_03".to_string();
    q.key(&l, Key::Down, false, t);
    assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Bluetooth(vec![BtOrder::Call(ActCall::Pair { device: pairing.clone() })]));
    q.confirm = Some((Question::Forget("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02".into()), t + CONFIRM));
    assert_eq!(q.bt_agent(AgentId(1), AgentRequest::RequestConfirmation { device: pairing.clone(), passkey: 1 }, t), QuickAction::Redraw);
    assert_eq!(q.confirm, None);
    q.confirm = Some((Question::Forget("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02".into()), t + CONFIRM));
    assert_eq!(
        q.bt_leaving(),
        vec![
            BtOrder::Reply(AgentId(1), AgentReply::Rejected),
            BtOrder::Call(ActCall::CancelPairing { device: pairing.clone() }),
            BtOrder::Forget(ActCall::Pair { device: pairing }),
            BtOrder::Call(ActCall::StopDiscovery { adapter: "/org/bluez/hci0".into() }),
        ]
    );
    assert_eq!(q.confirm, None, "leaving drops a pending Forget");
    q.confirm = Some((Question::Session(Session::Reboot), t + CONFIRM));
    q.bt_leaving();
    assert!(q.confirm.is_some(), "not a session question");
}

/// The Bluetooth timers join the panel's: the earliest deadline, and what `due` finds.
#[test]
fn bluetooth_deadlines_and_logs_go_through_due() {
    use crate::details::bt::CALL_DEADLINE;
    use crate::details::bt::order::BtOrder;
    use alpheus_sources::bluetooth::act::act_call::ActCall;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    q.follow_bt(&w.live(), Some(clavier_view()), t);
    q.key(&w.live(), Key::Enter, false, t);
    assert_eq!(q.deadline(), Some(t + CALL_DEADLINE));
    let connect = ActCall::Connect { device: "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02".into() };
    assert_eq!(
        q.due(t + CALL_DEADLINE),
        Due {
            redraw: true,
            bt_orders: vec![BtOrder::Forget(connect)],
            bt_logs: vec!["quick: bluetooth connect failed (timeout)".into()],
            ..Due::default()
        }
    );
    let (a, log) = q.bt_answered(
        &ActCall::StartDiscovery { adapter: "/org/bluez/hci0".into() },
        Err(ActError::Remote("org.bluez.Error.InProgress".into())),
        t,
    );
    assert_eq!((a, log.as_deref()), (QuickAction::Nothing, Some("quick: bluetooth discovery failed (org.bluez.Error.InProgress)")));
}

/// A left press on the device asked about is the forget question's second activation;
/// a press on any other line cancels it.
#[test]
fn a_press_on_the_asking_device_confirms_forget() {
    use crate::details::bt::order::BtOrder;
    use alpheus_sources::bluetooth::act::act_call::ActCall;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Bluetooth);
    q.follow_bt(&w.live(), Some(clavier_view()), t);
    let l = w.live();
    let clavier = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02".to_string();
    let row = |q: &Quick, line: Line| lines(&l, q).iter().position(|x| *x == line).unwrap() as u16;
    assert_eq!(q.key(&l, Key::Delete, false, t), QuickAction::Redraw);
    assert_eq!(q.press(&l, (3, row(&q, Line::BtNearby)), Button::Left, t), QuickAction::Redraw, "another line: cancelled");
    assert_eq!(q.confirm, None);
    q.key(&l, Key::Delete, false, t);
    assert_eq!(q.confirm, Some((Question::Forget(clavier.clone()), t + CONFIRM)));
    assert_eq!(
        q.press(&l, (3, row(&q, Line::BtDevice(0))), Button::Left, t + CONFIRM_AFTER),
        QuickAction::Bluetooth(vec![BtOrder::Call(ActCall::RemoveDevice { adapter: "/org/bluez/hci0".into(), device: clavier })])
    );
}

/// A left click on the Bluetooth row opens its detail.
#[test]
fn a_left_click_on_the_bluetooth_row_opens_the_detail() {
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    let at = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Bluetooth)).unwrap();
    assert_eq!(q.press(&l, (3, at as u16), Button::Left, Instant::now()), QuickAction::Redraw, "no view read yet");
    assert!(q.bt.open);
    assert_eq!(q.selected, Row::Bluetooth);
}

/// Space on the Bluetooth row is a power action with its 30 s deadline.
#[test]
fn the_rows_power_toggle_is_armed() {
    use crate::details::bt::CALL_DEADLINE;
    use crate::details::bt::step::Step;
    let mut w = World::full();
    w.bluetooth = Some(BtState::On { devices: vec![] });
    let t = Instant::now();
    let mut q = panel_opened_on(&w, Focus::Top);
    q.bt.view = Some(clavier_view());
    q.selected = Row::Bluetooth;
    q.key(&w.live(), Key::Char(' '), false, t);
    assert_eq!(q.bt.action.as_ref().map(|a| (a.step, a.deadline)), Some((Step::Power, Some(t + CALL_DEADLINE))));
}
