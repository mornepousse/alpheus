//! The nmcli steps, each through the executor: the Wi-Fi connection, its profile, its password.
//!
//! The password is read only when the profile may be shared, and goes straight into a `Secret`.
//!
//! The secret is never an argument, a log line or a `Debug`; the buffer `capture` returned is wiped
//! once its bytes are in the `Secret`, on every path.
//!
//! Never:
//! - read the secret before `payload::profile` has accepted the network;
//! - log anything but a fixed word.
//!
//! See: docs/features/network.md.

use std::time::Duration;

use alpheus_card::log::log;
use alpheus_card::secret::{Secret, wipe_bytes};
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::captured::limits::CaptureLimits;
use alpheus_common::exec::executor::Executor;

use super::payload::{self, active_wifi, payload as build_payload, secret_field};
use super::profile::Profile;
use super::refusal::Refusal;

/// The password's read: one line, 128 bytes, a minute (a polkit prompt of nmcli's own may ask first).
pub const SECRET_LIMITS: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(60), max_bytes: 128, max_lines: 1 };
/// The profile reads: short and small.
pub(super) const PROFILE_LIMITS: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(10), max_bytes: 4096, max_lines: 7 };
const ACTIVE_LIMITS: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(10), max_bytes: 16 * 1024, max_lines: 64 };

pub(super) const PROFILE_FIELDS: &str = "802-11-wireless.ssid,802-11-wireless.hidden,802-11-wireless-security.key-mgmt,\
802-11-wireless-security.psk-flags,802-11-wireless-security.wep-key-flags,802-11-wireless-security.wep-tx-keyidx,802-11-wireless-security.wep-key-type";

/// A NetworkManager uuid's longest, in bytes.
const UUID_MAX: usize = 64;

/// NetworkManager's uuid as this program passes it to nmcli, one argument: hexadecimal digits and
/// dashes only, never a leading dash, at most 64 bytes. The control center has its own copy: the
/// two are in different groups.
pub fn valid_uuid(s: &str) -> bool {
    (1..=UUID_MAX).contains(&s.len()) && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// What the steps came to.
pub enum Read {
    Code { profile: Profile, payload: Secret, secret: Option<Secret> },
    Refused(Refusal),
}

/// `nmcli args` read through the executor: a start failure is `NoNmcli`, a bad exit or a cap `NoState`
/// (the password's own read, `read_secret`, says `NoSecret`).
fn stdout(exec: &dyn Executor, args: &[&str], limits: CaptureLimits) -> Result<Vec<u8>, Refusal> {
    match exec.capture("nmcli", args, limits) {
        Ok(Captured { stdout, end: CaptureEnd::Exited(Some(0)) }) => Ok(stdout),
        Ok(_) => {
            log("nmcli failed");
            Err(Refusal::NoState)
        }
        Err(_) => {
            log("nmcli failed");
            Err(Refusal::NoNmcli)
        }
    }
}

/// The password's line, unescaped, in a new `Secret`; `capture`'s buffer is wiped on every path.
fn read_secret(exec: &dyn Executor, uuid: &str, field: &str) -> Result<Secret, Refusal> {
    let args = ["-s", "-g", field, "connection", "show", "uuid", uuid];
    let Ok(captured) = exec.capture("nmcli", &args, SECRET_LIMITS) else {
        log("nmcli failed");
        return Err(Refusal::NoSecret);
    };
    let Captured { mut stdout, end } = captured;
    let secret = secret_of(&stdout, &end);
    wipe_bytes(&mut stdout);
    secret
}

fn secret_of(stdout: &[u8], end: &CaptureEnd) -> Result<Secret, Refusal> {
    if *end != CaptureEnd::Exited(Some(0)) {
        log("nmcli failed");
        return Err(Refusal::NoSecret);
    }
    let line = stdout.split(|b| *b == b'\n').next().unwrap_or_default();
    let mut secret = Secret::new();
    if let Ok(text) = std::str::from_utf8(line) {
        for c in payload::unescaped(text) {
            if !secret.push(c) {
                break;
            }
        }
    }
    if secret.is_empty() {
        log("no secret");
        return Err(Refusal::NoSecret);
    }
    Ok(secret)
}

/// The three steps: the Wi-Fi connection (`uuid`, or the active one), its profile, its password.
pub fn read(exec: &dyn Executor, uuid: Option<&str>) -> Read {
    let uuid = match uuid {
        Some(u) if valid_uuid(u) => u.to_string(),
        Some(_) => return Read::Refused(Refusal::NotConnected),
        None => {
            let active = match stdout(exec, &["-g", "UUID,TYPE", "connection", "show", "--active"], ACTIVE_LIMITS) {
                Ok(active) => active,
                Err(r) => return Read::Refused(r),
            };
            let Some(uuid) = active_wifi(&active) else { return Read::Refused(Refusal::NotConnected) };
            uuid
        }
    };
    let lines = match stdout(exec, &["-g", PROFILE_FIELDS, "connection", "show", "uuid", &uuid], PROFILE_LIMITS) {
        Ok(lines) => lines,
        Err(r) => return Read::Refused(r),
    };
    // A profile without the wireless setting (an Ethernet one) prints nothing at all.
    if lines.iter().all(u8::is_ascii_whitespace) {
        return Read::Refused(Refusal::NotConnected);
    }
    let profile = match payload::profile(&lines) {
        Ok(p) => p,
        Err(r) => return Read::Refused(r),
    };
    let secret = match secret_field(profile.kind, profile.wep_key) {
        Some(field) => match read_secret(exec, &uuid, field) {
            Ok(s) => Some(s),
            Err(r) => return Read::Refused(r),
        },
        None => None,
    };
    match build_payload(&profile, secret.as_ref()) {
        Ok(payload) => Read::Code { profile, payload, secret },
        Err(r) => Read::Refused(r),
    }
}
