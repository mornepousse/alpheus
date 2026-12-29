//! Tests of the backends' error: its sentences.

use crate::backends::error::BackendError;
use crate::backends::error::unparsable;

#[test]
fn messages_in_english() {
    let m = |e: BackendError| e.to_string();
    assert_eq!(m(BackendError::Missing { tool: "wpctl".into() }), "wpctl not found");
    assert_eq!(m(BackendError::Timeout { tool: "bluetoothctl".into() }), "bluetoothctl is not responding");
    assert_eq!(
        m(BackendError::Failed { tool: "nmcli".into(), code: Some(8), stderr: "Error: boom\nmore".into() }),
        "nmcli failed (code 8): Error: boom"
    );
    assert_eq!(m(BackendError::Failed { tool: "nmcli".into(), code: Some(1), stderr: "".into() }), "nmcli failed (code 1)");
    assert_eq!(m(BackendError::Failed { tool: "nmcli".into(), code: None, stderr: "".into() }), "nmcli failed");
    assert_eq!(m(unparsable("wpctl", "missing section")), "unreadable output from wpctl: missing section");
    assert_eq!(m(BackendError::Daemon("the alpheus daemon is not running".into())), "the alpheus daemon is not running");
    assert_eq!(m(BackendError::NotConfigured("Log out is not configured".into())), "Log out is not configured");
}
