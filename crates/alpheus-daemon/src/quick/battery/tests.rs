//! Tests of the Battery row (`battery.rs`): its text, when it shows and where.

use super::*;
use crate::config::QuickConfig;
use crate::quick::{Focus, ROWS, Row, shown};
use crate::system::{Battery, Charge, PowerState, ProfileState};

fn limit(limited: bool, end: Option<u8>, one_shot: bool) -> ChargeLimit {
    ChargeLimit { limited, start: Some(75), end, health: Some(87), cycles: Some(277), one_shot }
}

/// A laptop at 64 %, on mains, with `limit`.
fn laptop(limit: Option<ChargeLimit>) -> PowerState {
    PowerState { laptop: Some(Battery { percent: 64, charge: Charge::PendingCharge }), peripherals: vec![], limit, on_mains: Some(true) }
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
    }
}

fn profile() -> ProfileState {
    ProfileState { active: Some(crate::system::Profile::Balanced), offered: crate::system::Profile::ALL.to_vec() }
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
    let (p, c) = (profile(), QuickConfig { mixer: Some(vec![]), ..QuickConfig::default() });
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
    let text =
        crate::quick::rows(&l, &q).rows.iter().map(|g| g.text().trim_end().to_string()).find(|t| t.contains("Battery")).expect("row");
    assert!(text.ends_with("Limited to 80 % ›"), "{text}");
}
