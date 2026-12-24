//! Tests of allowing a device by its id or through the picker.

use super::support::verb_context;
use crate::shield::state::reason::Reason;
use crate::shield::usb::Parsed;
use crate::shield::verbs::allow::allow_known;
use crate::shield::verbs::allow::device_name;
use crate::shield::verbs::allow::picked;
use crate::shield::verbs::allow::picker;
use crate::shield::verbs::allow::plan_allow_id;
use crate::shield::verbs::refusals::ERR_NO_ALLOW;
use crate::shield::verbs::refusals::ERR_NO_SUCH;
use crate::shield::verbs::refusals::ERR_OFF;
use crate::shield::verbs::refusals::ERR_UNKNOWN;
use crate::shield::verbs::verb_ctx::VerbCtx;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;

#[test]
fn the_picker_lines_ids_and_names_go_together() {
    use crate::shield::usb::UsbDevice;
    let d = |id, n: &str| UsbDevice { id, vid_pid: "1234:5678".into(), name: n.into() };
    let (lines, ids) = picker(&[d(7, "Test Keyboard"), d(12, "Test Stick")]);
    assert_eq!(lines, ["1234:5678  ·  Test Keyboard", "1234:5678  ·  Test Stick"]);
    assert_eq!(ids, [(7, "Test Keyboard".to_string()), (12, "Test Stick".to_string())]);
    // What the chosen index maps to: only a real position, never typed text. The name goes with the
    // id (the notice names the device; the listing is gone by then, so `?` was announced).
    assert_eq!(picked(&ids, Reply::Index(Some(1))), Some((12, "Test Stick".to_string())));
    assert_eq!(picked(&ids, Reply::Index(Some(2))), None);
    assert_eq!(picked(&ids, Reply::Index(None)), None, "typed text runs nothing");
    assert_eq!(picked(&ids, Reply::Chosen("1234:5678  ·  Test Stick".into())), None);
    assert_eq!(picked(&ids, Reply::Cancelled), None);
}

#[test]
fn the_panels_allow_names_the_device_from_its_listing() {
    use crate::shield::usb::UsbDevice;
    let d = |id, n: &str| UsbDevice { id, vid_pid: "1234:5678".into(), name: n.into() };
    let ok = Ok(Parsed { devices: vec![d(7, "Test Keyboard"), d(12, "Test Stick")], more: false });
    assert_eq!(device_name(Some(&ok), 12), "Test Stick");
    assert_eq!(device_name(Some(&ok), 99), "?", "an id the listing lacks");
    assert_eq!(device_name(Some(&Err(Reason::TimedOut)), 12), "?");
    assert_eq!(device_name(None, 12), "?");
}

#[test]
fn allow_by_id_refuses_an_id_not_in_the_last_listing() {
    let ctx = verb_context(Some(true));
    let known = [3, 5];
    assert_eq!(plan_allow_id(&ctx, &known, 4), Err(ERR_NO_SUCH), "an unplugged and re-plugged device has a new id");
    assert_eq!(plan_allow_id(&ctx, &known, 5), Ok(()));
    assert_eq!(plan_allow_id(&ctx, &[], 5), Err(ERR_NO_SUCH), "nothing listed yet");
    assert!(allow_known(&known, 3) && !allow_known(&known, 0));
}

#[test]
fn allow_by_id_refuses_like_the_verb_before_it_looks_at_the_id() {
    let known = [5];
    assert_eq!(plan_allow_id(&verb_context(None), &known, 5), Err(ERR_UNKNOWN));
    assert_eq!(plan_allow_id(&verb_context(Some(false)), &known, 5), Err(ERR_OFF));
    let no_allow = VerbCtx { can_allow: false, ..verb_context(Some(true)) };
    assert_eq!(plan_allow_id(&no_allow, &known, 5), Err(ERR_NO_ALLOW));
    let no_list = VerbCtx { can_list: false, ..verb_context(Some(true)) };
    assert_eq!(plan_allow_id(&no_list, &known, 5), Err(ERR_NO_ALLOW));
    let busy = VerbCtx { action_busy: true, ..verb_context(Some(true)) };
    assert_eq!(plan_allow_id(&busy, &known, 5), Err(ERR_BUSY));
}
