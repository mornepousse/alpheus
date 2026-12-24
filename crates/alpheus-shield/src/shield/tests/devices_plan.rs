//! Tests of the plan and the body of `shield devices`.

use crate::shield::state::reason::Reason;
use crate::shield::usb::Parsed;
use crate::shield::usb::UsbDevice;
use crate::shield::verbs::devices_plan::DevicesPlan;
use crate::shield::verbs::devices_plan::devices_body;
use crate::shield::verbs::devices_plan::plan_devices;
use crate::shield::verbs::verb_ctx::VerbCtx;
use alpheus_common::wire::shield::ShieldBody;
use alpheus_common::wire::shield::blocked_device::BlockedDevice;

// ---- the control center's verbs ----

fn usb(id: u32, vid_pid: &str, name: &str) -> UsbDevice {
    UsbDevice { id, vid_pid: vid_pid.into(), name: name.into() }
}

#[test]
fn devices_plan_follows_the_state() {
    let ctx = |state, can_list| VerbCtx { state, action_busy: false, can_list, can_allow: true };
    assert_eq!(plan_devices(&ctx(None, true)), DevicesPlan::Answer(ShieldBody::Unknown));
    assert_eq!(plan_devices(&ctx(Some(false), true)), DevicesPlan::Answer(ShieldBody::Off));
    assert_eq!(plan_devices(&ctx(Some(true), false)), DevicesPlan::Answer(ShieldBody::Unlisted), "no `blocked` command");
    assert_eq!(plan_devices(&ctx(Some(true), true)), DevicesPlan::Read);
    // A running command does not stop the reading.
    let busy = VerbCtx { action_busy: true, ..ctx(Some(true), true) };
    assert_eq!(plan_devices(&busy), DevicesPlan::Read);
}

#[test]
fn the_listing_becomes_the_body() {
    let parsed = Parsed { devices: vec![usb(3, "1234:5678", "Stick"), usb(5, "abcd:0001", "Keyboard")], more: false };
    let want = ShieldBody::Listed(vec![
        BlockedDevice { id: 3, vid_pid: "1234:5678".into(), name: "Stick".into() },
        BlockedDevice { id: 5, vid_pid: "abcd:0001".into(), name: "Keyboard".into() },
    ]);
    assert_eq!(devices_body(Some(true), Ok(&parsed)), want);
    assert_eq!(devices_body(Some(true), Err(Reason::CouldNotStart)), ShieldBody::Unlisted);
    // The mode went off, or became unreadable, while the list was read.
    assert_eq!(devices_body(Some(false), Ok(&parsed)), ShieldBody::Off);
    assert_eq!(devices_body(None, Ok(&parsed)), ShieldBody::Unknown);
    // Only the first 32, the panel's order.
    let many = Parsed { devices: (0..64).map(|id| usb(id, "1234:5678", "x")).collect(), more: true };
    let ShieldBody::Listed(shown) = devices_body(Some(true), Ok(&many)) else { panic!("listed") };
    assert_eq!(shown.len(), 32);
    assert_eq!(shown[31].id, 31);
}
