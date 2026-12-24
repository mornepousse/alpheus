//! The `fake-shield` of Shield mode's tests: the stub that stands in for the privileged commands
//! and the record it keeps.

use super::{Sway, wait_until_executable};
use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The blocked devices `fake-shield list` prints (USBGuard's `list-devices` format, fictional ones).
pub const SHIELD_DEVICES: [&str; 2] = [
    "7: block id abcd:0001 serial \"\" name \"Test Keyboard\" hash \"h1\" parent-hash \"p1\" via-port \"1-2\" with-interface 03:01:01 with-connect-type \"hotplug\"",
    "12: block id 1234:5678 serial \"\" name \"Test Stick\" hash \"h2\" parent-hash \"p2\" via-port \"1-3\" with-interface 08:06:50 with-connect-type \"hotplug\"",
];

/// The `fake-shield` of Shield mode's tests (never a real `pkexec`, `usbguard` or `systemctl`):
/// `<runtime>/bin/fake-shield`, paths baked in (the daemon's environment is cleared). With no
/// argument it does nothing and exits 0 (the executable probe has no side effect). `on` creates
/// `flag`, `slow` exits 0 at once and creates it a second later (the grace's case: `timeout` moves it to its own process group, which the runner's group kill at the exit then leaves, given the 0.3 s the stub waits for that), `off` removes it, `fail` exits 126, `list`
/// appends `list` to `record` and prints `devices` blocked devices (`SHIELD_DEVICES`, then synthetic ones), `allow <id>` appends
/// `allow <id>`. Every invocation with an argument is appended to `record` as well, as
/// `run <arguments>` for `on`, `off` and `fail`.
pub fn shield_stub(sway: &Sway, flag: &Path, record: &Path, devices: usize, list_secs: u32) -> PathBuf {
    let bin = sway.runtime.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(flag.parent().unwrap()).unwrap();
    // The two fixtures, then synthetic ones (ids from 100) up to `devices`: the memory tests list ten.
    let synthetic = (SHIELD_DEVICES.len()..devices).map(|n| {
        format!(
            "{}: block id 1234:{:04x} serial \"\" name \"Test Device {n}\" hash \"h{n}\" parent-hash \"p{n}\" via-port \"1-{n}\" with-interface 08:06:50 with-connect-type \"hotplug\"",
            100 + n,
            n
        )
    });
    let lines: String = SHIELD_DEVICES.iter().map(|l| l.to_string()).chain(synthetic).take(devices).fold(String::new(), |mut out, l| {
        let _ = writeln!(out, "printf '%s\\n' '{l}'");
        out
    });
    let script = format!(
        "#!/bin/sh\n# Fake privileged command of Shield mode's tests: touches or removes the flag, records, nothing else.\n\
         [ $# -eq 0 ] && exit 0\n\
         case \"$1\" in\n\
         on) printf '%s\\n' 'run on' >> '{record}'; touch '{flag}' ;;\n\
         off) printf '%s\\n' 'run off' >> '{record}'; rm -f '{flag}' ;;\n\
         slow) printf '%s\\n' 'run slow' >> '{record}'; timeout 10 /bin/sh -c \"sleep 1; touch '{flag}'\" </dev/null >/dev/null 2>&1 & sleep 0.3 ;;\n\
         fail) printf '%s\\n' 'run fail' >> '{record}'; exit 126 ;;\n\
         list) printf '%s\\n' 'list' >> '{record}'; sleep {list_secs}\n{lines};;\n\
         allow) printf '%s\\n' \"allow $2\" >> '{record}' ;;\n\
         esac\n",
        record = record.display(),
        flag = flag.display(),
        list_secs = list_secs,
    );
    let path = bin.join("fake-shield");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    wait_until_executable(&path);
    path
}

/// What `fake-shield` recorded, in order.
pub fn shield_record(record: &Path) -> Vec<String> {
    fs::read_to_string(record).unwrap_or_default().lines().map(String::from).collect()
}
