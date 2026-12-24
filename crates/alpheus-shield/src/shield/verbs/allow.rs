//! Allowing a blocked device: by its id, or through the picker.

use crate::shield::state::reason::Reason;
use crate::shield::usb;
use crate::shield::usb::Parsed;
use crate::shield::usb::UsbDevice;
use crate::shield::verbs::refusals::ERR_NO_ALLOW;
use crate::shield::verbs::refusals::ERR_NO_SUCH;
use crate::shield::verbs::refusals::ERR_OFF;
use crate::shield::verbs::refusals::ERR_UNKNOWN;
use crate::shield::verbs::verb_ctx::VerbCtx;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;

/// The picker's prompt.
pub const PICKER_PROMPT: &str = "Allow a blocked USB device";

/// Whether `id` is one of the ids of the daemon's last listing.
pub fn allow_known(ids: &[u32], id: u32) -> bool {
    ids.contains(&id)
}

/// Whether `shield allow <id>` may run: the picker's conditions in the picker's order, then the id
/// must be one of the last listing (`known`): USBGuard gives a re-plugged device a new id, so an
/// old one must never reach `allow`.
pub fn plan_allow_id(context: &VerbCtx, known: &[u32], id: u32) -> Result<(), &'static str> {
    match context.state {
        None => Err(ERR_UNKNOWN),
        Some(false) => Err(ERR_OFF),
        Some(true) if !(context.can_allow && context.can_list) => Err(ERR_NO_ALLOW),
        Some(true) if context.action_busy => Err(ERR_BUSY),
        Some(true) if !allow_known(known, id) => Err(ERR_NO_SUCH),
        Some(true) => Ok(()),
    }
}

/// The picker's lines and, in the same order, the device ids they stand for (the ids never reach
/// the box: a chosen position maps back to one).
pub fn picker(devices: &[UsbDevice]) -> (Vec<String>, Vec<(u32, String)>) {
    (devices.iter().map(usb::picker_line).collect(), devices.iter().map(|d| (d.id, d.name.clone())).collect())
}

/// The name the notice gives a device the panel allows (the listing it was picked from); `?` when
/// that listing no longer has it.
pub fn device_name(listing: Option<&Result<Parsed, Reason>>, id: u32) -> String {
    let Some(Ok(parsed)) = listing else { return "?".to_string() };
    for device in &parsed.devices {
        if device.id == id {
            return device.name.clone();
        }
    }
    "?".to_string()
}

/// The id and name a picker's answer stands for: a chosen position only. Typed text (`Index(None)`), a
/// line's text, Escape or an out-of-range position run nothing.
pub fn picked(ids: &[(u32, String)], reply: Reply) -> Option<(u32, String)> {
    match reply {
        Reply::Index(Some(i)) => ids.get(i).cloned(),
        _ => None,
    }
}
