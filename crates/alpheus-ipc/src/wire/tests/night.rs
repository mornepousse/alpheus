//! Tests of the `night-light` reply's body.

use crate::wire::night::state::NightState;
use crate::wire::night::*;

#[test]
fn night_body_round_trips() {
    let bodies = [
        NightBody::Off,
        NightBody::On { state: NightState::Auto, in_use: false },
        NightBody::On { state: NightState::OnUntil(7 * 60 + 12), in_use: true },
        NightBody::On { state: NightState::OffUntil(0), in_use: true },
        NightBody::On { state: NightState::OffUntil(23 * 60 + 59), in_use: false },
    ];
    for b in bodies {
        assert_eq!(decode(&encode(&b)), Ok(b), "{b:?}");
    }
    assert_eq!(encode(&NightBody::On { state: NightState::OnUntil(432), in_use: true }), "on-until 07:12\nin-use yes\n");
}

#[test]
fn night_body_refuses_bad_text() {
    for bad in [
        "",
        "dim\n",
        "off\nin-use no\n",
        "auto\n",
        "auto\nin-use maybe\n",
        "auto\nin-use no\nin-use no\n",
        "on-until 24:00\nin-use no\n",
        "on-until 12:60\nin-use no\n",
        "on-until 7:12\nin-use no\n",
        "on-until 07-12\nin-use no\n",
        "off-until\nin-use no\n",
    ] {
        assert!(decode(bad).is_err(), "{bad:?}");
    }
}
