//! Tests of the `shield-devices` reply's body.

use crate::wire::shield::blocked_device::BlockedDevice;
use crate::wire::shield::*;

fn device(id: u32) -> BlockedDevice {
    BlockedDevice { id, vid_pid: "1234:abcd".into(), name: "Example Mouse".into() }
}

#[test]
fn shield_body_round_trips() {
    let bodies = [
        ShieldBody::Off,
        ShieldBody::Unknown,
        ShieldBody::Unlisted,
        ShieldBody::Listed(vec![]),
        ShieldBody::Listed(vec![device(7), BlockedDevice { id: u32::MAX, vid_pid: "0000:ffff".into(), name: String::new() }]),
        ShieldBody::Listed((0..DEVICES_SHOWN as u32).map(device).collect()),
        ShieldBody::Listed(vec![BlockedDevice { name: "é".repeat(MAX_NAME_CHARS), ..device(1) }]),
    ];
    for b in bodies {
        assert_eq!(decode(&encode(&b)), Ok(b.clone()), "{b:?}");
    }
    assert_eq!(encode(&ShieldBody::Listed(vec![device(7)])), "listed 1\n7\t1234:abcd\tExample Mouse\n");
}

#[test]
fn shield_body_refuses_bad_text() {
    let many = format!("listed 33\n{}", "1\t1234:abcd\tx\n".repeat(33));
    let long = format!("listed 1\n1\t1234:abcd\t{}\n", "x".repeat(4097));
    let name65 = format!("listed 1\n1\t1234:abcd\t{}\n", "x".repeat(MAX_NAME_CHARS + 1));
    for bad in [
        "",
        "on\n",
        "off\nunknown\n",
        "listed\n",
        "listed 1\n",
        "listed 1\n7\t1234:abcd\tA\n8\t1234:abcd\tB\n",
        "listed 2\n7\t1234:abcd\tA\n",
        "listed 1\n7\t12345:abcd\tA\n",
        "listed 1\n7\t1234:ABCD\tA\n",
        "listed 1\n7\t1234abcd\tA\n",
        "listed 1\n0x1f\t1234:abcd\tA\n",
        "listed 1\n-1\t1234:abcd\tA\n",
        "listed 1\n7\t1234:abcd\tA\tB\n",
        "listed 1\n7\t1234:abcd\n",
        "listed 1\n7\t1234:abcd\tA\u{7}\n",
        many.as_str(),
        long.as_str(),
        name65.as_str(),
    ] {
        assert!(decode(bad).is_err(), "{:?}", &bad[..bad.len().min(60)]);
    }
}

#[test]
fn the_encoder_writes_only_what_the_decoder_takes() {
    let unclean = BlockedDevice { name: format!("A\tB\nC{}", "x".repeat(100)), ..device(3) };
    let bad_id = BlockedDevice { vid_pid: "oops".into(), ..device(4) };
    let many: Vec<_> = (0..40).map(device).collect();
    let text = encode(&ShieldBody::Listed(vec![unclean, bad_id]));
    let Ok(ShieldBody::Listed(got)) = decode(&text) else { panic!("{text:?}") };
    assert_eq!(got.len(), 1, "the malformed id is left out");
    assert!(got[0].name.starts_with("A B C") && got[0].name.chars().count() == MAX_NAME_CHARS);
    let Ok(ShieldBody::Listed(got)) = decode(&encode(&ShieldBody::Listed(many))) else { panic!() };
    assert_eq!(got.len(), DEVICES_SHOWN);
}
