//! Tests of the Battery row (`panel.rs`): its text, when it shows and where.

use crate::details::battery::*;
use crate::layout::line::{Line, lines};
use crate::layout::row::{Row, shown};
use crate::panel::focus::Focus;
use crate::panel::live::Live;
use crate::panel::quick::Quick;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::grid::Grid;
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_ipc::wire::battery::BatteryBody;
use alpheus_ipc::wire::battery::info::BatteryInfo;
use alpheus_sources::network::portal_ask::PortalAsk;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::charge_limit::ChargeLimit;
use alpheus_vocab::power::power_state::PowerState;

fn limit(limited: bool, end: Option<u8>, one_shot: bool) -> ChargeLimit {
    ChargeLimit { limited, start: Some(75), end, health: Some(87), cycles: Some(277), one_shot }
}

/// A laptop at 64 %, on mains, with `limit`.
fn laptop(limit: Option<ChargeLimit>) -> PowerState {
    PowerState {
        laptop: Some(Battery { percent: 64, charge: Charge::PendingCharge }),
        limit,
        on_mains: Some(true),
        ..PowerState::default()
    }
}

fn live<'a>(power: Option<&'a PowerState>, profile: &'a ProfileState, config: &'a QuickConfig) -> Live<'a> {
    Live {
        sound: None,
        dnd: None,
        dnd_end: None,
        profile: Some(profile),
        config,
        bluetooth: None,
        shield: None,
        battery: power,
        charge_limit: Some(true),
        night: None,
        session_builtins: true,
        session_countdown: 0,
        portal: PortalAsk::default(),
    }
}

fn profile() -> ProfileState {
    ProfileState {
        active: Some(alpheus_sources::power::profile::Profile::Balanced),
        offered: alpheus_sources::power::profile::Profile::ALL.to_vec(),
    }
}

#[test]
fn the_row_text_follows_the_limit() {
    assert_eq!(row_text(&limit(true, Some(80), false)), "Limited to 80 %");
    assert_eq!(row_text(&limit(true, None, false)), "Limited");
    assert_eq!(row_text(&limit(false, Some(80), false)), "No limit");
    assert_eq!(row_text(&limit(false, Some(80), true)), "Charging to 100 %");
}

#[test]
fn the_one_shot_wins_over_the_limit() {
    // The instant between the press and UPower's answer: still limited, already charging to 100 %.
    assert_eq!(row_text(&limit(true, Some(80), true)), "Charging to 100 %");
}

#[test]
fn the_row_shows_only_with_a_limitable_laptop_battery_that_is_read() {
    let (p, c) = (profile(), QuickConfig::default());
    let with = laptop(Some(limit(true, Some(80), false)));
    assert!(shows(&live(Some(&with), &p, &c)));
    let no_limit = laptop(None);
    assert!(!shows(&live(Some(&no_limit), &p, &c)), "UPower cannot limit it");
    let no_laptop = PowerState { laptop: None, ..laptop(Some(limit(true, Some(80), false))) };
    assert!(!shows(&live(Some(&no_laptop), &p, &c)), "no laptop battery");
    assert!(!shows(&live(None, &p, &c)), "the feed is not Ready");
}

#[test]
fn the_row_sits_right_under_the_profile_row() {
    let (p, c) = (profile(), QuickConfig { mixer: alpheus_common::exec::argv::Override::Off, ..QuickConfig::default() });
    let with = laptop(Some(limit(true, Some(80), false)));
    let l = live(Some(&with), &p, &c);
    let q = Quick::new(Focus::Top, &l, vec![], None, [None, None], 40);
    let rows = shown(&l, &q);
    let at = rows.iter().position(|r| *r == Row::Profile).expect("profile row");
    assert_eq!(rows.get(at + 1), Some(&Row::Battery));
    let none = Live { battery: None, ..l };
    assert!(!shown(&none, &q).contains(&Row::Battery));
}

#[test]
fn the_row_reads_its_state_and_an_arrow() {
    let (p, c) = (profile(), QuickConfig::default());
    let with = laptop(Some(limit(true, Some(80), false)));
    let l = live(Some(&with), &p, &c);
    let q = Quick::new(Focus::Top, &l, vec![], None, [None, None], 40);
    let text = crate::layout::draw::rows(&l, &q)
        .rows
        .iter()
        .map(|g| g.text().trim_end().to_string())
        .find(|t| t.contains("Battery"))
        .expect("row");
    assert!(text.ends_with("Limited to 80 % ›"), "{text}");
}

/// `power` with the key `key`, on a default config and profile.
fn detail_live<'a>(power: &'a PowerState, key: Option<bool>, p: &'a ProfileState, c: &'a QuickConfig) -> Live<'a> {
    Live { charge_limit: key, ..live(Some(power), p, c) }
}

fn on_battery(mut p: PowerState) -> PowerState {
    p.on_mains = Some(false);
    p
}

#[test]
fn the_detail_lines_are_the_header_then_what_is_known() {
    let (p, c) = (profile(), QuickConfig::default());
    let full = laptop(Some(limit(true, Some(80), false)));
    let d = BatteryDetail { open: true };
    assert_eq!(
        d.lines(&detail_live(&full, Some(true), &p, &c)),
        [Line::BatteryHeader, Line::Separator, Line::BatteryHealth, Line::BatteryLimit, Line::BatteryButton]
    );
    // No health, no limit thresholds, no key: the header alone.
    let bare = laptop(Some(ChargeLimit { health: None, start: None, end: None, ..limit(true, None, false) }));
    assert_eq!(d.lines(&detail_live(&bare, None, &p, &c)), [Line::BatteryHeader, Line::Separator]);
    // A start threshold without an end is no limit to show: "75 %" would read as a cap at 75.
    let start_only = laptop(Some(ChargeLimit { health: None, start: Some(75), end: None, ..limit(true, None, false) }));
    let l = detail_live(&start_only, None, &p, &c);
    assert_eq!(d.lines(&l), [Line::BatteryHeader, Line::Separator]);
    assert_eq!(drawn(&d, &l, Line::BatteryLimit), "");
}

/// A line as drawn: its label on the left and its value on the right, the blanks between collapsed
/// to `|` (the label and the value are what the spec fixes, not the padding).
fn drawn(d: &BatteryDetail, l: &Live, line: Line) -> String {
    let mut g = Grid::empty(crate::panel::quick::WIDTH + 2);
    d.draw(&mut g, l, line);
    let t = g.text();
    let t = t.trim();
    match t.find("   ") {
        Some(at) => format!("{}|{}", &t[..at], t[at..].trim_start()),
        None => t.to_string(),
    }
}

#[test]
fn the_detail_values_read_as_the_mockup() {
    let (p, c) = (profile(), QuickConfig::default());
    let d = BatteryDetail { open: true };
    let full = laptop(Some(limit(true, Some(80), false)));
    let l = detail_live(&full, Some(true), &p, &c);
    assert_eq!(drawn(&d, &l, Line::BatteryHeader), "‹ Battery|Limited to 80 %");
    assert_eq!(drawn(&d, &l, Line::BatteryHealth), "Health|87 %  (277 cycles)");
    assert_eq!(drawn(&d, &l, Line::BatteryLimit), "Limit|75 – 80 %");
    assert_eq!(drawn(&d, &l, Line::BatteryButton), "Charge to 100 % until unplugged");
    let odd = laptop(Some(ChargeLimit { cycles: None, start: None, ..limit(true, Some(80), true) }));
    let l = detail_live(&odd, Some(true), &p, &c);
    assert_eq!(drawn(&d, &l, Line::BatteryHealth), "Health|87 %");
    assert_eq!(drawn(&d, &l, Line::BatteryLimit), "Limit|80 %");
    assert_eq!(drawn(&d, &l, Line::BatteryButton), "Keep the limit");
}

#[test]
fn the_button_needs_the_key_the_limit_and_the_mains_or_the_one_shot() {
    let (p, c) = (profile(), QuickConfig::default());
    let on = laptop(Some(limit(true, Some(80), false)));
    assert_eq!(button(&detail_live(&on, Some(true), &p, &c)), Some("Charge to 100 % until unplugged"));
    assert_eq!(button(&detail_live(&on, None, &p, &c)), None, "key unset");
    assert_eq!(button(&detail_live(&on, Some(false), &p, &c)), None, "key false");
    let off_mains = on_battery(on.clone());
    assert_eq!(button(&detail_live(&off_mains, Some(true), &p, &c)), None, "on battery");
    let unknown = PowerState { on_mains: None, ..on };
    assert_eq!(button(&detail_live(&unknown, Some(true), &p, &c)), None, "no line power device");
    let no_limit = laptop(Some(limit(false, Some(80), false)));
    assert_eq!(button(&detail_live(&no_limit, Some(true), &p, &c)), None, "limit off, no one-shot");
    let shot = laptop(Some(limit(false, Some(80), true)));
    assert_eq!(button(&detail_live(&shot, Some(true), &p, &c)), Some("Keep the limit"));
}

#[test]
fn enter_on_the_button_asks_the_one_shot_then_the_limit_back() {
    let (p, c) = (profile(), QuickConfig::default());
    let on = laptop(Some(limit(true, Some(80), false)));
    let mut d = BatteryDetail::default();
    d.open();
    assert_eq!(d.key(&detail_live(&on, Some(true), &p, &c), Key::Enter), QuickAction::ChargeLimit(true));
    assert!(d.open, "the detail stays open");
    let shot = laptop(Some(limit(false, Some(80), true)));
    assert_eq!(d.key(&detail_live(&shot, Some(true), &p, &c), Key::Enter), QuickAction::ChargeLimit(false));
    assert_eq!(d.press(&detail_live(&on, Some(true), &p, &c), Line::BatteryButton, Button::Left), QuickAction::ChargeLimit(true));
    assert_eq!(d.press(&detail_live(&on, Some(true), &p, &c), Line::BatteryButton, Button::Right), QuickAction::Nothing);
}

#[test]
fn without_the_key_nothing_asks_a_charge_limit() {
    let (p, c) = (profile(), QuickConfig::default());
    for key in [None, Some(false)] {
        let on = laptop(Some(limit(true, Some(80), false)));
        let shot = laptop(Some(limit(false, Some(80), true)));
        for power in [&on, &shot] {
            let l = detail_live(power, key, &p, &c);
            let mut d = BatteryDetail::default();
            d.open();
            for k in [Key::Enter, Key::Right, Key::Char(' '), Key::Down, Key::Up] {
                assert!(!matches!(d.key(&l, k), QuickAction::ChargeLimit(_)), "{k:?}");
            }
            for line in [Line::BatteryButton, Line::BatteryHeader, Line::BatteryHealth] {
                assert!(!matches!(d.press(&l, line, Button::Left), QuickAction::ChargeLimit(_)), "{line:?}");
            }
            // The row too: every key and a click on it only open the detail.
            let now = std::time::Instant::now();
            for k in [Key::Enter, Key::Right, Key::Char(' ')] {
                let mut q = Quick::new(Focus::Top, &l, vec![], None, [None, None], 40);
                q.selected = Row::Battery;
                assert!(!matches!(q.key(&l, k, false, now), QuickAction::ChargeLimit(_)), "row {k:?}");
            }
            let mut q = Quick::new(Focus::Top, &l, vec![], None, [None, None], 40);
            let at = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Battery)).expect("row") as u16;
            assert!(!matches!(q.press(&l, (3, at), Button::Left, now), QuickAction::ChargeLimit(_)), "row click");
        }
    }
}

#[test]
fn escape_and_left_and_the_header_close_the_detail() {
    let (p, c) = (profile(), QuickConfig::default());
    let on = laptop(Some(limit(true, Some(80), false)));
    let l = detail_live(&on, Some(true), &p, &c);
    for k in [Key::Escape, Key::Left] {
        let mut d = BatteryDetail::default();
        d.open();
        assert_eq!(d.key(&l, k), QuickAction::Redraw);
        assert!(!d.open);
    }
    let mut d = BatteryDetail::default();
    d.open();
    assert_eq!(d.press(&l, Line::BatteryHeader, Button::Left), QuickAction::Redraw);
    assert!(!d.open);
}

#[test]
fn the_row_opens_the_detail_and_it_closes_when_the_row_goes() {
    let (p, c) = (profile(), QuickConfig::default());
    let on = laptop(Some(limit(true, Some(80), false)));
    let l = detail_live(&on, Some(true), &p, &c);
    let mut q = Quick::new(Focus::Top, &l, vec![], None, [None, None], 40);
    let now = std::time::Instant::now();
    q.selected = Row::Battery;
    assert_eq!(q.key(&l, Key::Enter, false, now), QuickAction::Redraw);
    assert!(q.battery.open);
    // UPower goes (the feed is down) or the battery can no longer be limited: Review Focus 5.
    for gone in [Live { battery: None, ..l }, Live { battery: Some(&laptop(None)), ..l }] {
        q.battery.open = true;
        q.fit(&gone);
        assert!(!q.battery.open);
        assert_ne!(q.selected, Row::Battery);
    }
}

#[test]
fn a_click_on_the_row_opens_the_detail_and_the_button_line_follows_the_state() {
    let (p, c) = (profile(), QuickConfig::default());
    let on = laptop(Some(limit(true, Some(80), false)));
    let l = detail_live(&on, Some(true), &p, &c);
    let mut q = Quick::new(Focus::Top, &l, vec![], None, [None, None], 40);
    let now = std::time::Instant::now();
    let at = lines(&l, &q).iter().position(|x| *x == Line::Row(Row::Battery)).expect("row") as u16;
    assert_eq!(q.press(&l, (3, at), Button::Left, now), QuickAction::Redraw);
    assert!(q.battery.open);
    let all = lines(&l, &q);
    assert_eq!(all.last(), Some(&Line::BatteryButton));
    let at = all.len() as u16 - 1;
    assert_eq!(q.press(&l, (3, at), Button::Left, now), QuickAction::ChargeLimit(true));
}

fn info(body: BatteryBody) -> BatteryInfo {
    match body {
        BatteryBody::On(i) => i,
        BatteryBody::Off => panic!("expected a limitable battery"),
    }
}

#[test]
fn battery_body_follows_the_reading() {
    let desktop = PowerState { laptop: None, limit: Some(limit(true, Some(80), false)), on_mains: Some(true), ..PowerState::default() };
    assert_eq!(battery_body(Some(&desktop), Some(true)), BatteryBody::Off, "no laptop battery");
    assert_eq!(battery_body(Some(&laptop(None)), Some(true)), BatteryBody::Off, "UPower cannot limit");
    assert_eq!(battery_body(None, Some(true)), BatteryBody::Off, "no reading");

    let on_mains = laptop(Some(limit(true, Some(80), false)));
    let i = info(battery_body(Some(&on_mains), Some(true)));
    assert_eq!((i.limit, i.health, i.cycles, i.on_mains), (Some((75, 80)), Some(87), Some(277), Some(true)));
    assert!(i.can_one_shot && !i.one_shot);
    assert!(!info(battery_body(Some(&on_mains), None)).can_one_shot, "the key is not true");
    let off_mains = PowerState { on_mains: Some(false), ..on_mains };
    assert!(!info(battery_body(Some(&off_mains), Some(true))).can_one_shot, "off mains");
    let one_shot = laptop(Some(limit(false, Some(80), true)));
    let i = info(battery_body(Some(&one_shot), Some(true)));
    assert!(i.one_shot && i.can_one_shot, "the one-shot can be ended");
    let no_end = laptop(Some(ChargeLimit { end: None, ..limit(true, None, false) }));
    assert_eq!(info(battery_body(Some(&no_end), Some(true))).limit, None, "a start alone is no limit");
}

#[test]
fn the_power_line_shows_watts_and_remaining_time_when_known() {
    let (p, c) = (profile(), QuickConfig::default());
    let mut d = BatteryDetail::default();
    d.open();

    let discharging = PowerState {
        laptop: Some(Battery { percent: 64, charge: Charge::Discharging }),
        limit: Some(limit(true, Some(80), false)),
        on_mains: Some(false),
        rate_dw: Some(124),
        time_left_s: Some(12_000),
        ..PowerState::default()
    };
    let l = detail_live(&discharging, Some(true), &p, &c);
    assert!(d.lines(&l).contains(&Line::BatteryPower));
    assert_eq!(drawn(&d, &l, Line::BatteryPower), "Power|12.4 W · 3h 20m left");

    let charging = PowerState { laptop: Some(Battery { percent: 64, charge: Charge::Charging }), time_left_s: Some(2_520), ..discharging };
    let l = detail_live(&charging, Some(true), &p, &c);
    assert_eq!(drawn(&d, &l, Line::BatteryPower), "Power|12.4 W · 42m to full");
}
