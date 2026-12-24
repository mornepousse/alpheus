//! Tests of what `shield status` prints.

use crate::shield::state::reason::Reason;
use crate::shield::usb::Parsed;
use crate::shield::usb::UsbDevice;
use crate::shield::verbs::status::status_text;

#[test]
fn the_status_text_lists_the_devices_only_while_on_and_listable() {
    let p = Parsed {
        devices: vec![
            UsbDevice { id: 1, vid_pid: "1234:5678".into(), name: "Test Stick".into() },
            UsbDevice { id: 2, vid_pid: "abcd:0001".into(), name: "Test Keyboard".into() },
        ],
        more: false,
    };
    assert_eq!(
        status_text(Some(true), Some(Ok(&p))),
        "Shield: on\nBlocked USB devices:\n  1234:5678  ·  Test Stick\n  abcd:0001  ·  Test Keyboard"
    );
    assert_eq!(status_text(Some(true), Some(Ok(&Parsed::default()))), "Shield: on\nBlocked USB devices: none");
    assert_eq!(status_text(Some(true), Some(Err(Reason::TimedOut))), "Shield: on\nBlocked USB devices: cannot list (timed out)");
    assert_eq!(status_text(Some(true), None), "Shield: on", "no device list configured");
    assert_eq!(status_text(Some(false), Some(Ok(&p))), "Shield: off");
    assert_eq!(status_text(None, None), "Shield: unknown");
}

#[test]
fn the_status_text_never_passes_the_reply_cap() {
    use crate::shield::usb::UsbDevice;
    use alpheus_common::launcher_ipc::limits::MAX_SHIELD_BODY;
    // 64 devices of 64 four-byte characters: 256 bytes a name, past 16 KiB in all.
    let name = "\u{1F600}".repeat(64);
    let devices: Vec<UsbDevice> = (0..64).map(|id| UsbDevice { id, vid_pid: "1234:5678".into(), name: name.clone() }).collect();
    let p = Parsed { devices, more: false };
    let text = status_text(Some(true), Some(Ok(&p)));
    assert!(text.len() <= MAX_SHIELD_BODY, "{} bytes", text.len());
    let last = text.lines().last().unwrap();
    assert!(last.starts_with("  \u{2026} ") && last.ends_with(" more"), "the cut is said: {last}");
    let shown = text.lines().filter(|l| l.contains(&name)).count();
    assert!(shown > 0 && last.contains(&(64 - shown).to_string()), "{shown} shown, {last}");
    // A short list is never cut.
    let few = Parsed { devices: p.devices[..3].to_vec(), more: false };
    let text = status_text(Some(true), Some(Ok(&few)));
    assert_eq!(text.lines().count(), 5);
    assert!(!text.contains(" more"));
}
