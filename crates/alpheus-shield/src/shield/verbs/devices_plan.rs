//! `DevicesPlan`, what the daemon does for `shield devices`, and the body of its reply.

use crate::shield::state::reason::Reason;
use crate::shield::usb::Parsed;
use crate::shield::verbs::verb_ctx::VerbCtx;
use alpheus_common::wire::shield::DEVICES_SHOWN;
use alpheus_common::wire::shield::ShieldBody;
use alpheus_common::wire::shield::blocked_device::BlockedDevice;

/// What the daemon does for `shield devices`, decided without side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicesPlan {
    /// Answer at once.
    Answer(ShieldBody),
    /// Read the blocked devices, then answer with them (`devices_body`).
    Read,
}

/// The plan for `shield devices`: the devices are read only while the mode is on and `blocked` is
/// set, as for `status`; a running command does not stop the read.
pub fn plan_devices(context: &VerbCtx) -> DevicesPlan {
    match (context.state, context.can_list) {
        (None, _) => DevicesPlan::Answer(ShieldBody::Unknown),
        (Some(false), _) => DevicesPlan::Answer(ShieldBody::Off),
        (Some(true), false) => DevicesPlan::Answer(ShieldBody::Unlisted),
        (Some(true), true) => DevicesPlan::Read,
    }
}

/// The body of a `shield devices` reply once the read ended: the first `DEVICES_SHOWN` devices in
/// the panel's order, or why there are none (the mode may have changed while the list was read).
pub fn devices_body(state: Option<bool>, result: Result<&Parsed, Reason>) -> ShieldBody {
    match (state, result) {
        (None, _) => ShieldBody::Unknown,
        (Some(false), _) => ShieldBody::Off,
        (Some(true), Err(_)) => ShieldBody::Unlisted,
        (Some(true), Ok(parsed)) => ShieldBody::Listed(
            parsed
                .devices
                .iter()
                .take(DEVICES_SHOWN)
                .map(|d| BlockedDevice { id: d.id, vid_pid: d.vid_pid.clone(), name: d.name.clone() })
                .collect(),
        ),
    }
}
