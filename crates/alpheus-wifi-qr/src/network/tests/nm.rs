//! Tests of the nmcli steps, over the fake executor (never a real nmcli).

use std::time::Duration;

use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::fake::FakeExecutor;

use crate::network::nm::{PROFILE_FIELDS, PROFILE_LIMITS, Read, SECRET_LIMITS, read, valid_uuid};
use crate::network::refusal::Refusal;

const UUID: &str = "bbbb1111-2222-4333-8444-555555555555";
const PASSWORD: &str = "fake-pass-1234";
const ACTIVE: &str = "nmcli -g UUID,TYPE connection show --active";
const PROFILE: &str = "nmcli -g 802-11-wireless.ssid,802-11-wireless.hidden,802-11-wireless-security.key-mgmt,802-11-wireless-security.psk-flags,802-11-wireless-security.wep-key-flags,802-11-wireless-security.wep-tx-keyidx,802-11-wireless-security.wep-key-type connection show uuid bbbb1111-2222-4333-8444-555555555555";
const SECRET: &str = "nmcli -s -g 802-11-wireless-security.psk connection show uuid bbbb1111-2222-4333-8444-555555555555";

fn out(text: &str) -> Captured {
    Captured { stdout: text.as_bytes().to_vec(), end: CaptureEnd::Exited(Some(0)) }
}

fn wifi(exec: &FakeExecutor, key_mgmt: &str, psk_flags: &str) {
    exec.capture_ok(ACTIVE, out(&format!("aaaa1111-2222-4333-8444-555555555555:802-3-ethernet\n{UUID}:802-11-wireless\n")));
    exec.capture_ok(PROFILE, out(&format!("Maison-Test\nno\n{key_mgmt}\n{psk_flags}\n\n")));
}

fn refusal(r: Read) -> Refusal {
    match r {
        Read::Refused(r) => r,
        Read::Code { .. } => panic!("a code"),
    }
}

#[test]
fn the_exact_lines_in_order() {
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    exec.capture_ok(SECRET, out(&format!("{PASSWORD}\n")));
    let Read::Code { profile, payload, secret } = read(&exec, None) else { panic!("refused") };
    assert_eq!(exec.calls(), [ACTIVE, PROFILE, SECRET]);
    assert_eq!(profile.ssid, "Maison-Test");
    assert_eq!(payload.bytes(), b"WIFI:S:Maison-Test;T:WPA;P:fake-pass-1234;;");
    assert_eq!(secret.expect("the password").bytes(), PASSWORD.as_bytes());
}

#[test]
fn a_given_uuid_skips_the_active_list() {
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    exec.capture_ok(SECRET, out(&format!("{PASSWORD}\n")));
    assert!(matches!(read(&exec, Some(UUID)), Read::Code { .. }));
    assert_eq!(exec.calls(), [PROFILE, SECRET]);
}

#[test]
fn no_secret_line_for_a_refused_network_or_flags_1_or_2() {
    for (key, flags, want) in [
        ("wpa-eap", "0 (none)", Refusal::Enterprise),
        ("owe", "0 (none)", Refusal::EnhancedOpen),
        ("wpa-psk", "1 (agent-owned)", Refusal::NotStored),
        ("wpa-psk", "2 (not saved)", Refusal::NotStored),
    ] {
        let exec = FakeExecutor::new();
        wifi(&exec, key, flags);
        exec.capture_ok(SECRET, out(&format!("{PASSWORD}\n")));
        assert_eq!(refusal(read(&exec, None)), want, "{key} {flags}");
        assert_eq!(exec.calls(), [ACTIVE, PROFILE], "the secret is never read for {key} {flags}");
    }
}

#[test]
fn no_secret_line_for_an_open_network() {
    let exec = FakeExecutor::new();
    wifi(&exec, "", "");
    let Read::Code { payload, secret, .. } = read(&exec, None) else { panic!("refused") };
    assert_eq!(payload.bytes(), b"WIFI:S:Maison-Test;T:nopass;;");
    assert!(secret.is_none());
    assert_eq!(exec.calls(), [ACTIVE, PROFILE]);
}

#[test]
fn the_secret_is_never_an_argument() {
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    exec.capture_ok(SECRET, out(&format!("{PASSWORD}\n")));
    read(&exec, None);
    assert!(exec.calls().iter().all(|c| !c.contains(PASSWORD)), "{:?}", exec.calls());
}

#[test]
fn secret_limits_are_one_line_128_bytes_60_s() {
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    exec.capture_ok(SECRET, out(&format!("{PASSWORD}\n")));
    read(&exec, None);
    let limits = exec.capture_limits();
    assert_eq!(limits[2], SECRET_LIMITS);
    assert_eq!((SECRET_LIMITS.max_lines, SECRET_LIMITS.max_bytes, SECRET_LIMITS.deadline.as_secs()), (1, 128, 60));
    assert!(limits[..2].iter().all(|l| l.deadline.as_secs() <= 10), "the profile reads are short");
}

#[test]
fn a_secret_that_cannot_be_read_is_could_not_read() {
    for end in [CaptureEnd::Capped, CaptureEnd::TimedOut, CaptureEnd::Exited(Some(1)), CaptureEnd::Exited(None)] {
        let exec = FakeExecutor::new();
        wifi(&exec, "wpa-psk", "0 (none)");
        exec.capture_ok(SECRET, Captured { stdout: format!("{PASSWORD}\n").into_bytes(), end });
        assert_eq!(refusal(read(&exec, None)), Refusal::NoSecret);
    }
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    exec.capture_ok(SECRET, out("\n"));
    assert_eq!(refusal(read(&exec, None)), Refusal::NoSecret, "an empty line");
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    assert_eq!(refusal(read(&exec, None)), Refusal::NoSecret, "nmcli could not start");
}

#[test]
fn an_open_network_has_no_security_lines() {
    let exec = FakeExecutor::new();
    exec.capture_ok(ACTIVE, out(&format!("{UUID}:802-11-wireless\n")));
    exec.capture_ok(PROFILE, out("Maison-Test\nno\n"));
    let Read::Code { payload, .. } = read(&exec, None) else { panic!("refused") };
    assert_eq!(payload.bytes(), b"WIFI:S:Maison-Test;T:nopass;;");
}

#[test]
fn nmcli_escapes_only_colon_and_backslash() {
    // clients/cli (src/nmcli/utils.c, print_required_fields and print_data_cell): a `:` or a `\`
    // in a terse value is preceded by a backslash, nothing else is.
    for (line, want) in [("a\\:b\\\\c", "a:b\\c"), ("\\\\\\:", "\\:"), ("p\\;w,d\"x", "p\\;w,d\"x"), ("tail\\\\", "tail\\")] {
        let exec = FakeExecutor::new();
        wifi(&exec, "wpa-psk", "0 (none)");
        exec.capture_ok(SECRET, out(&format!("{line}\n")));
        let Read::Code { secret, .. } = read(&exec, None) else { panic!("refused") };
        assert_eq!(secret.unwrap().bytes(), want.as_bytes(), "{line}");
    }
}

#[test]
fn an_escaped_password_is_unescaped() {
    let exec = FakeExecutor::new();
    wifi(&exec, "wpa-psk", "0 (none)");
    exec.capture_ok(SECRET, out("pa\\:ss\\\\word\n"));
    let Read::Code { secret, .. } = read(&exec, None) else { panic!("refused") };
    assert_eq!(secret.unwrap().bytes(), br"pa:ss\word");
}

#[test]
fn a_failed_profile_read_is_could_not_read() {
    let exec = FakeExecutor::new();
    exec.capture_ok(ACTIVE, out(&format!("{UUID}:802-11-wireless\n")));
    exec.capture_ok(PROFILE, Captured { stdout: Vec::new(), end: CaptureEnd::Exited(Some(1)) });
    assert_eq!(refusal(read(&exec, None)), Refusal::NoState);
    assert_eq!(exec.calls(), [ACTIVE, PROFILE]);
}

#[test]
fn a_failed_active_read_is_not_a_password_failure() {
    for end in [CaptureEnd::Capped, CaptureEnd::TimedOut, CaptureEnd::Exited(Some(1)), CaptureEnd::Exited(None)] {
        let exec = FakeExecutor::new();
        exec.capture_ok(ACTIVE, Captured { stdout: format!("{UUID}:802-11-wireless\n").into_bytes(), end });
        assert_eq!(refusal(read(&exec, None)), Refusal::NoState);
        assert_eq!(exec.calls(), [ACTIVE], "nothing is read after a failed list");
    }
}

#[test]
fn nmcli_that_cannot_start_is_its_own_refusal() {
    let exec = FakeExecutor::new();
    exec.capture_ok(ACTIVE, out(&format!("{UUID}:802-11-wireless\n")));
    assert_eq!(refusal(read(&exec, None)), Refusal::NoNmcli, "the profile read");
    assert_eq!(exec.calls(), [ACTIVE, PROFILE]);
}

#[test]
fn a_uuid_with_no_wireless_setting_is_not_connected() {
    // `-g` prints nothing for a profile without the wireless setting (an Ethernet one).
    let exec = FakeExecutor::new();
    exec.capture_ok(PROFILE, out(""));
    assert_eq!(refusal(read(&exec, Some(UUID))), Refusal::NotConnected);
    assert_eq!(exec.calls(), [PROFILE]);
}

#[test]
fn no_wireless_line_is_not_connected() {
    let exec = FakeExecutor::new();
    exec.capture_ok(ACTIVE, out("aaaa1111-2222-4333-8444-555555555555:802-3-ethernet\n"));
    assert_eq!(refusal(read(&exec, None)), Refusal::NotConnected);
    let exec = FakeExecutor::new();
    assert_eq!(refusal(read(&exec, None)), Refusal::NoNmcli, "nmcli could not start");
    assert_eq!(exec.calls(), [ACTIVE]);
}

#[test]
fn uuids_are_checked_before_any_use() {
    assert!(valid_uuid("11111111-2222-4333-8444-555555555555"));
    for bad in ["", "-1111", "1111 2222", "1111;rm", "g111", &"a".repeat(65)] {
        assert!(!valid_uuid(bad), "{bad:?}");
    }
}

#[test]
fn an_invalid_uuid_reads_nothing() {
    let exec = FakeExecutor::new();
    assert_eq!(refusal(read(&exec, Some("-x"))), Refusal::NotConnected);
    assert!(exec.calls().is_empty());
}

#[test]
fn a_wep_network_reads_the_key_it_transmits_with() {
    let exec = FakeExecutor::new();
    exec.capture_ok(ACTIVE, out(&format!("{UUID}:802-11-wireless\n")));
    exec.capture_ok(PROFILE, out("Maison-Test\nno\nnone\n\n0 (none)\n2\n"));
    exec.capture_ok(&SECRET.replace(".psk", ".wep-key2"), out("abcde\n"));
    let Read::Code { payload, .. } = read(&exec, None) else { panic!("refused") };
    assert_eq!(payload.bytes(), b"WIFI:S:Maison-Test;T:WEP;P:abcde;;");
}

#[test]
fn the_profile_limits_hold_a_line_per_field_asked() {
    // nmcli prints one line per present field: a WPA profile prints all of them, and the cut at
    // `max_lines` (a line past it) would end the read as a failure.
    let fields = PROFILE_FIELDS.split(',').count();
    assert!(PROFILE_LIMITS.max_lines >= fields, "{} lines for {fields} fields", PROFILE_LIMITS.max_lines);
}

/// The fake executor ignores limits: a real capture of a WEP profile's seven lines shows the cut.
#[test]
fn a_seven_line_profile_is_read_whole_under_the_profile_limits() {
    let exec = alpheus_common::exec::system::SystemExecutor::new(Duration::from_secs(5));
    let script = "printf 'Maison-Test\\nno\\nnone\\n0 (none)\\n0 (none)\\n0\\n1 (key)\\n'";
    let c = exec.capture("sh", &["-c", script], PROFILE_LIMITS).unwrap();
    assert_eq!(c.end, CaptureEnd::Exited(Some(0)));
    assert_eq!(c.stdout.iter().filter(|b| **b == b'\n').count(), 7);
}
