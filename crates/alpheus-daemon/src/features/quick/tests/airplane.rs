//! Tests of the airplane row inside the quick panel: its place, the one `rfkill` command, the hard block, and the re-read after a radio row.

use super::*;

fn airplane_command_of(block: bool) -> QuickAction {
    let verb = if block { "block" } else { "unblock" };
    run_of(&["rfkill", verb, "wlan", "bluetooth", "wwan"], if block { "airplane on" } else { "airplane off" })
}

/// The panel open on `w` with the Wi-Fi row shown and airplane mode `a`, its row selected.
fn airplane_panel(w: &World, a: Airplane) -> Quick {
    let mut q = panel_opened_on(w, Focus::Top);
    q.set_wifi(Some(wifi_state(true, true, false)), Instant::now());
    q.set_airplane(Some(a));
    q.selected = Row::Airplane;
    q
}

#[test]
fn airplane_row_sits_above_wifi() {
    let w = World::full();
    let l = w.live();
    let q = airplane_panel(&w, Airplane::Off);
    let rows = shown(&l, &q);
    let at = rows.iter().position(|r| *r == Row::Airplane).unwrap();
    assert_eq!(rows[at + 1], Row::Wifi, "right above the Wi-Fi: {rows:?}");
    let all = lines(&l, &q);
    let line = all.iter().position(|x| *x == Line::Row(Row::Airplane)).unwrap();
    assert_eq!(all[line - 1], Line::Separator, "the first of the radios' block");
    let texts = row_texts(&rows_of(&l, &q));
    assert!(texts[line].contains(AIRPLANE) && texts[line].contains("Airplane mode") && texts[line].ends_with("○ off"), "{texts:?}");
    let mut q = q;
    q.set_airplane(Some(Airplane::On));
    assert!(row_texts(&rows_of(&l, &q))[line].ends_with("ON  ●"));
    q.set_airplane(None);
    assert!(!shown(&l, &q).contains(&Row::Airplane), "no radio, no row");
}

#[test]
fn airplane_toggle_runs_one_rfkill_for_the_three_types_and_nothing_when_hard_blocked() {
    // Space, Enter and a click run one rfkill for the three types.
    {
        let w = World::full();
        let l = w.live();
        let t = Instant::now();
        let mut q = airplane_panel(&w, Airplane::Off);
        assert_eq!(q.key(&l, Key::Char(' '), false, t), airplane_command_of(true));
        assert_eq!(q.reread_airplane, Some(t + TOGGLE_REREAD), "re-read once rfkill ran");
        assert_eq!(q.deadline(), Some(t + TOGGLE_REREAD));
        assert_eq!(q.due(t + TOGGLE_REREAD), Due { airplane: true, ..Due::default() });
        assert_eq!(q.reread_airplane, None, "once");
        let mut q = airplane_panel(&w, Airplane::On);
        assert_eq!(q.key(&l, Key::Char(' '), false, t), airplane_command_of(false), "leaving unblocks all three");
        let mut q = airplane_panel(&w, Airplane::Off);
        assert_eq!(q.key(&l, Key::Enter, false, t), airplane_command_of(true), "Enter acts as Space");
        let mut q = airplane_panel(&w, Airplane::Off);
        assert_eq!(q.key(&l, Key::Char(' '), true, t), QuickAction::Nothing, "a held Space acts once");
        let line = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Airplane)).unwrap() as u16;
        q.selected = Row::Volume;
        assert_eq!(q.press(&l, (5, line), Button::Left, t), airplane_command_of(true), "a click is Enter");
        assert_eq!(q.selected, Row::Airplane);
    }
    // Hard blocked: Space and Enter do nothing and the row says so.
    {
        let w = World::full();
        let l = w.live();
        let t = Instant::now();
        let mut q = airplane_panel(&w, Airplane::HardBlocked);
        assert_eq!(q.key(&l, Key::Char(' '), false, t), QuickAction::Nothing);
        assert_eq!(q.key(&l, Key::Enter, false, t), QuickAction::Nothing);
        assert_eq!(q.reread_airplane, None, "nothing ran: nothing to re-read");
        let line = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Airplane)).unwrap();
        assert!(row_texts(&rows_of(&l, &q))[line].ends_with("hard blocked"), "{:?}", row_texts(&rows_of(&l, &q)));
    }
}

#[test]
fn a_radio_row_switch_rereads_airplane() {
    let mut w = World::full();
    let t = Instant::now();
    {
        let l = w.live();
        let mut q = airplane_panel(&w, Airplane::On);
        q.selected = Row::Wifi;
        assert_eq!(q.key(&l, Key::Char(' '), false, t), run_of(&["nmcli", "radio", "wifi", "off"], "wifi off"));
        assert_eq!(q.reread_airplane, Some(t + TOGGLE_REREAD), "the Wi-Fi radio switched: airplane re-read");
        assert!(q.due(t + TOGGLE_REREAD).airplane);
        let mut q = airplane_panel(&w, Airplane::On);
        q.selected = Row::Wifi;
        q.key(&l, Key::Enter, false, t);
        assert_eq!(q.reread_airplane, None, "opening the detail switches nothing");
        let mut q = panel_opened_on(&w, Focus::Top);
        q.set_wifi(Some(wifi_state(true, true, false)), t);
        q.selected = Row::Wifi;
        q.key(&l, Key::Char(' '), false, t);
        assert_eq!(q.reread_airplane, None, "no airplane row (off, or no radio): nothing to re-read");
    }
    w.bluetooth = Some(BtState::Off);
    let l = w.live();
    let mut q = airplane_panel(&w, Airplane::On);
    q.bt.view = Some(BtView {
        adapter: Some(alpheus_sources::system::BtAdapter { path: "/org/bluez/hci0".into(), powered: false, blocked: true }),
        ..BtView::default()
    });
    q.selected = Row::Bluetooth;
    assert_eq!(q.key(&l, Key::Char(' '), false, t), run_of(&["rfkill", "unblock", "bluetooth"], "bluetooth unblock"));
    assert_eq!(q.reread_airplane, Some(t + TOGGLE_REREAD), "rfkill unblocked the Bluetooth: airplane re-read");
    assert!(q.due(t + TOGGLE_REREAD).airplane);
}

#[test]
fn airplane_off_reads_nothing() {
    let root = std::env::temp_dir().join(format!("alpheus-{}-quick-rfkill", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let d = root.join("rfkill0");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("type"), "wlan\n").unwrap();
    std::fs::write(d.join("soft"), "0\n").unwrap();
    std::fs::write(d.join("hard"), "0\n").unwrap();
    let mut c = QuickConfig { rfkill_dir: root.clone(), ..QuickConfig::default() };
    assert_eq!(app::airplane_at_open(&c), Some(Airplane::Off), "the radio read");
    c.airplane = false;
    assert_eq!(app::airplane_at_open(&c), None, "airplane = false: nothing read, no row");
    let _ = std::fs::remove_dir_all(&root);
    let w = World::full();
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Top);
    q.set_airplane(app::airplane_at_open(&c));
    assert!(!shown(&l, &q).contains(&Row::Airplane));
}
