//! The private-`PATH` fakes of the control center's tests: each tool a tab reads is a shell script
//! that prints an anonymised fixture (`FIXTURES`), records its calls and
//! fails anything it does not know, so no real session tool ever runs and nothing is changed.
//! Included through `#[path]` by `memory.rs` and `cpu.rs`.

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The fixtures sit beside the crate that parses them.
const FIXTURES: [&str; 2] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../shell/alpheus-ipc/tests/fixtures"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../alpheus-center/tests/fixtures"),
];

fn fixture(name: &str) -> String {
    let path = FIXTURES.iter().map(|d| Path::new(d).join(name)).find(|p| p.is_file()).unwrap();
    fs::read_to_string(path).unwrap()
}

/// `text` as one single-quoted shell word.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// A fake `name` in `bin`: it appends `name` to `<bin>/calls` (which tabs were really visited),
/// then for each (shell pattern over its arguments, output) prints the output with the shell's own
/// `printf` (no other program, so PATH needs nothing else), and fails any other call, appending it
/// to `<bin>/unexpected`: a write such as `wpctl set-volume` never succeeds, never reaches the real
/// tool, and a read whose argv changed is caught instead of measuring an error screen.
fn fake(bin: &Path, name: &str, answers: &[(&str, String)]) {
    let calls = quoted(&bin.join("calls").display().to_string());
    let unexpected = quoted(&bin.join("unexpected").display().to_string());
    let mut script = format!(
        "#!/bin/sh\n# Fake {name} of the control center's memory test: prints a fixture, changes nothing.\n\
         printf '%s\\n' {name} >> {calls}\ncase \"$*\" in\n"
    );
    for (pattern, out) in answers {
        let _ = writeln!(script, "  {pattern}) printf '%s' {} ;;", quoted(out));
    }
    let _ = write!(script, "  *) printf '%s\\n' \"{name} $*\" >> {unexpected}; exit 1 ;;\nesac\n");
    let path = bin.join(name);
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The reads every tab makes, answered from the fixtures.
pub fn fake_tools(bin: &Path) {
    fs::create_dir_all(bin).unwrap();
    fake(bin, "wpctl", &[("'status'", fixture("wpctl-status.txt")), ("'get-volume @DEFAULT_AUDIO_SINK@'", "Volume: 0.45\n".into())]);
    // The Network tab's full lists: 32 networks (16 of them saved) and 16 VPN profiles, anonymised.
    let wifi_list: String = (0..32).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "{}:cafe-net-{i:02}:{}:WPA2", if i == 0 { "*" } else { " " }, 90 - i);
        out
    });
    let profiles: String = (0..16).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "00000000-0000-4000-8000-0000000000{i:02}:802-11-wireless");
        out
    });
    let vpns: String = (0..16).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "work-vpn-{i:02}:11111111-2222-4333-8444-0000000000{i:02}:vpn:{}", if i == 0 { "yes" } else { "no" });
        out
    });
    fake(
        bin,
        "nmcli",
        &[
            ("'-t radio wifi'", "enabled\n".into()),
            ("*'connection show --active'", fixture("nmcli-active.txt")),
            ("'-t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan no'", wifi_list),
            ("'-t -f UUID,TYPE connection show'", profiles),
            ("'-g 802-11-wireless.ssid connection show uuid '*", "cafe-net-00\n".into()),
            ("'-t -f NAME,UUID,TYPE,ACTIVE connection show'", vpns),
            ("'device wifi rescan'", String::new()),
            ("'-t -f CONNECTIVITY general'", "full\n".into()),
        ],
    );
    fake(
        bin,
        "bluetoothctl",
        &[
            ("'show'", fixture("bluetoothctl-show.txt")),
            ("'devices Connected'", fixture("bluetoothctl-devices.txt")),
            ("'devices Paired'", fixture("bluetoothctl-devices.txt")),
        ],
    );
    fake(bin, "brightnessctl", &[("'-m --class=backlight info'", "intel_backlight,backlight,600,60%,1000\n".into())]);
    fake(bin, "powerprofilesctl", &[("'list'", fixture("powerprofilesctl-list.txt"))]);
    fake(
        bin,
        "systemctl",
        &[
            ("*'list-units --failed'*", fixture("diag-failed-system.json")),
            ("*'list-units --type=service'*", fixture("diag-failed-system.json")),
            ("*'show --property='*", fixture("diag-show-restarts.txt")),
            ("*'show-environment'", fixture("diag-show-environment.txt")),
            ("'--version'", "systemd 257 (257.6)\n".into()),
        ],
    );
    fake(
        bin,
        "systemd-analyze",
        &[
            ("'time --no-pager'", "Startup finished in 2.1s (kernel) + 5.3s (userspace) = 7.4s\n".into()),
            ("'blame --no-pager'", fixture("diag-blame.txt")),
        ],
    );
    fake(bin, "coredumpctl", &[("'list '*", fixture("diag-coredumps.json"))]);
    fake(bin, "journalctl", &[("*", fixture("diag-journal.jsonl"))]);
}
