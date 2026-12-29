//! Tests of the automatic power saving.

use crate::auto::power_acts::PowerActs;
use crate::auto::power_saver::PowerSaver;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn at(percent: u8, charge: Charge) -> Option<Battery> {
    Some(Battery { percent, charge })
}

fn profiles(active: Option<Profile>) -> ProfileState {
    ProfileState { active, offered: Profile::ALL.to_vec() }
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn level(n: u8) -> Option<(String, u8)> {
    Some(("intel_backlight".to_string(), n))
}

fn saver() -> PowerSaver {
    PowerSaver::new(20, 5)
}

/// The edge at 20 % from `Balanced` and 60 % of brightness, and alpheus's own profile echoed back.
fn after_the_edge() -> PowerSaver {
    let mut p = saver();
    let acts = p.battery(at(20, Charge::Discharging), None, &profiles(Some(Profile::Balanced)), level(60));
    assert_eq!(acts.profile, Some(Profile::PowerSaver));
    p.profile(Some(Profile::PowerSaver));
    p
}

#[test]
fn fires_once_on_the_edge() {
    let mut p = saver();
    let balanced = profiles(Some(Profile::Balanced));
    assert_eq!(p.battery(at(21, Charge::Discharging), None, &balanced, level(60)), PowerActs::default());
    let acts = p.battery(at(20, Charge::Discharging), None, &balanced, level(60));
    assert_eq!(acts, PowerActs { profile: Some(Profile::PowerSaver), brightness: Some(("intel_backlight".into(), 55)), saving: Some(20) });
    for percent in [19, 18, 21, 19] {
        let acts = p.battery(at(percent, Charge::Discharging), None, &balanced, level(55));
        assert_eq!(acts, PowerActs::default(), "{percent} %");
    }
}

#[test]
fn restores_on_mains() {
    let mut p = after_the_edge();
    let acts = p.battery(at(30, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(55));
    assert_eq!(acts.profile, Some(Profile::Balanced));
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 60)));
    assert_eq!(acts.saving, None, "the bubble is for the edge only");
    let again = p.battery(at(31, Charge::Charging), None, &profiles(Some(Profile::Balanced)), level(60));
    assert_eq!(again, PowerActs::default(), "restored once");
}

#[test]
fn a_hand_change_blocks_its_restore_only() {
    let mut p = after_the_edge();
    p.profile(Some(Profile::Performance));
    let acts = p.battery(at(40, Charge::Full), None, &profiles(Some(Profile::Performance)), level(55));
    assert_eq!(acts.profile, None, "the user chose that profile");
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 60)));

    // Mirror: the profile is still ours, the brightness was moved by hand.
    let mut p = after_the_edge();
    let acts = p.battery(at(40, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(70));
    assert_eq!(acts.profile, Some(Profile::Balanced));
    assert_eq!(acts.brightness, None, "the user moved it");
}

#[test]
fn a_power_saver_already_on_is_the_users() {
    let mut p = saver();
    let acts = p.battery(at(20, Charge::Discharging), None, &profiles(Some(Profile::PowerSaver)), level(60));
    assert_eq!(acts.profile, None);
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 55)));
    p.profile(Some(Profile::PowerSaver));
    let acts = p.battery(at(50, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(55));
    assert_eq!(acts.profile, None, "nothing was saved");
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 60)));
}

#[test]
fn rearms_only_after_mains() {
    let mut p = after_the_edge();
    let saver_on = profiles(Some(Profile::PowerSaver));
    assert_eq!(p.battery(at(15, Charge::Discharging), None, &saver_on, level(55)), PowerActs::default());
    p.battery(at(30, Charge::Charging), None, &saver_on, level(55));
    let acts = p.battery(at(20, Charge::Discharging), None, &profiles(Some(Profile::Balanced)), level(60));
    assert_eq!(acts.saving, Some(20), "fires again");
}

#[test]
fn an_unknown_charge_neither_fires_nor_rearms() {
    let mut p = saver();
    let balanced = profiles(Some(Profile::Balanced));
    assert_eq!(p.battery(at(10, Charge::Unknown), None, &balanced, level(60)), PowerActs::default(), "does not fire");
    let mut p = after_the_edge();
    let saver_on = profiles(Some(Profile::PowerSaver));
    assert_eq!(p.battery(at(15, Charge::Unknown), None, &saver_on, level(55)), PowerActs::default());
    assert_eq!(p.battery(None, None, &saver_on, level(55)), PowerActs::default(), "no reading at all");
    assert_eq!(p.battery(at(15, Charge::Discharging), None, &saver_on, level(55)), PowerActs::default(), "still disarmed");
}

#[test]
fn missing_services() {
    let mut p = saver();
    let acts = p.battery(at(20, Charge::Discharging), None, &ProfileState::default(), level(60));
    assert_eq!((acts.profile, acts.brightness.is_some(), acts.saving), (None, true, Some(20)), "brightness only");
    let mut p = saver();
    let acts = p.battery(at(20, Charge::Discharging), None, &profiles(Some(Profile::Balanced)), None);
    assert_eq!((acts.profile, acts.brightness, acts.saving), (Some(Profile::PowerSaver), None, Some(20)), "profile only");
    let mut p = saver();
    let no_saver = ProfileState { active: Some(Profile::Balanced), offered: vec![Profile::Balanced, Profile::Performance] };
    assert_eq!(p.battery(at(20, Charge::Discharging), None, &no_saver, None), PowerActs::default(), "power-saver not offered");
    let mut p = saver();
    assert_eq!(p.battery(None, None, &profiles(Some(Profile::Balanced)), level(60)), PowerActs::default(), "no battery");
}

#[test]
fn never_below_the_minimum() {
    let mut p = saver();
    let acts = p.battery(at(20, Charge::Discharging), None, &ProfileState::default(), level(3));
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 1)));
    let mut p = saver();
    let acts = p.battery(at(20, Charge::Discharging), None, &ProfileState::default(), level(1));
    assert_eq!(acts, PowerActs::default());
}

#[test]
fn a_profile_the_user_left_and_came_back_to_stays_the_users() {
    let mut p = after_the_edge();
    p.profile(Some(Profile::Performance));
    p.profile(Some(Profile::PowerSaver));
    let acts = p.battery(at(40, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(55));
    assert_eq!(acts.profile, None, "power-saver again, but chosen by the user");
}

#[test]
fn an_unknown_charge_on_mains_is_mains() {
    let mut p = after_the_edge();
    let saver_on = profiles(Some(Profile::PowerSaver));
    let acts = p.battery(at(30, Charge::Unknown), Some(true), &saver_on, level(55));
    assert_eq!(acts.profile, Some(Profile::Balanced));
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 60)));
    let acts = p.battery(at(15, Charge::Discharging), Some(false), &profiles(Some(Profile::Balanced)), level(60));
    assert_eq!(acts.saving, Some(15), "re-armed");
    // Unknown with the mains absent or unknown still does nothing.
    let mut p = after_the_edge();
    for mains in [None, Some(false)] {
        assert_eq!(p.battery(at(30, Charge::Unknown), mains, &saver_on, level(55)), PowerActs::default());
    }
    assert_eq!(p.battery(at(15, Charge::Discharging), None, &saver_on, level(55)), PowerActs::default(), "still disarmed");
}

#[test]
fn a_low_resolution_backlight_is_restored_within_its_quantum() {
    // A maximum of 10: one step is 10 %, so the 55 % that was set reads back as 60.
    let mut p = after_the_edge();
    p.quantum(10);
    let acts = p.battery(at(30, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(60));
    assert_eq!(acts.brightness, Some(("intel_backlight".into(), 60)));
    // Two quanta away is the user's.
    let mut p = after_the_edge();
    p.quantum(10);
    let acts = p.battery(at(30, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(70));
    assert_eq!(acts.brightness, None);
    // With an exact scale, one percent off is the user's.
    let mut p = after_the_edge();
    p.quantum(1);
    assert_eq!(p.battery(at(30, Charge::Charging), None, &profiles(Some(Profile::PowerSaver)), level(57)).brightness, None);
}
