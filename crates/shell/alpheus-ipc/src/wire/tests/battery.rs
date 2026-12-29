//! Tests of the `battery` reply's body.

use crate::wire::battery::info::BatteryInfo;
use crate::wire::battery::*;

fn info() -> BatteryInfo {
    BatteryInfo { limit: Some((75, 80)), one_shot: false, can_one_shot: true, health: Some(87), cycles: Some(277), on_mains: Some(true) }
}

#[test]
fn battery_body_round_trips() {
    let bodies = [
        BatteryBody::Off,
        BatteryBody::On(info()),
        BatteryBody::On(BatteryInfo { limit: None, one_shot: true, can_one_shot: false, health: None, cycles: None, on_mains: None }),
        BatteryBody::On(BatteryInfo { health: Some(100), cycles: None, on_mains: Some(false), ..info() }),
        BatteryBody::On(BatteryInfo { limit: Some((0, 100)), cycles: Some(u32::MAX), ..info() }),
    ];
    for b in bodies {
        assert_eq!(decode(&encode(&b)), Ok(b), "{b:?}");
    }
    assert_eq!(encode(&BatteryBody::On(info())), "limitable\nlimit 75 80\none-shot off\ncan-one-shot yes\nhealth 87 277\non-mains yes\n");
}

#[test]
fn battery_body_refuses_bad_text() {
    let good = encode(&BatteryBody::On(info()));
    let twice = format!("{good}limit none\n");
    let long = format!("limitable\nlimit {}\n", "9".repeat(4097));
    for bad in [
        "",
        "on\n",
        "off\nlimit none\n",
        "limitable\n",
        "limitable\nlimit 75 80\none-shot off\ncan-one-shot yes\n",
        "limitable\nlimit 80 75\none-shot off\ncan-one-shot yes\non-mains yes\n",
        "limitable\nlimit 75 101\none-shot off\ncan-one-shot yes\non-mains yes\n",
        "limitable\nlimit none\none-shot maybe\ncan-one-shot yes\non-mains yes\n",
        "limitable\nlimit none\none-shot off\ncan-one-shot yes\nhealth 101\non-mains yes\n",
        "limitable\nlimit none\none-shot off\ncan-one-shot yes\nvoltage 3\non-mains yes\n",
        "limitable\nlimit none\n\none-shot off\ncan-one-shot yes\non-mains yes\n",
        twice.as_str(),
        long.as_str(),
    ] {
        assert!(decode(bad).is_err(), "{:?}", &bad[..bad.len().min(60)]);
    }
}
