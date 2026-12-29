//! The memory of `alpheus-wifi-qr` while its card is shown, and nothing left after the close (Escape,
//! and a refused network). The program runs on the isolated headless sway; its `nmcli` is a fake
//! script, never a real nmcli, never the user's session.
//!
//! Like the keyring prompt, the program makes itself undumpable at start, which closes its
//! `smaps_rollup` to the user's other processes: it is started in a user namespace of its own, so
//! this test (the namespace's owner) may still read it.
//!
//! **Release only**:
//! `nice -n 19 nix develop -c cargo test -q --release -p alpheus-guard-tests --test wifi_qr_memory -- --include-ignored --test-threads=1`

mod common;

use common::polkit::{build_sibling, coreutils, fake_script};
use common::{GroupChild, Sway, TempDir, process_alive, wtype};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(10);
/// The highest PSS while the card is shown, KB: the first measurement plus 25 %, rounded up to the
/// half megabyte. First run (2026-12-15, release, pc-simu): 5,566 KB; 6,957 KB with the 25 %, so 7 MB.
const PSS_MAX_KB: u64 = 7 * 1024;
/// The peak resident size (`VmHWM`), KB, on the same rule. 7,960 KB measured, 9,950 KB with the 25 %, so 10 MB.
const PEAK_MAX_KB: u64 = 10 * 1024;

fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these bounds are tuned for the release binary — \
         nix develop -c cargo test --release -p alpheus-guard-tests --test wifi_qr_memory -- --include-ignored --test-threads=1"
    );
}

#[test]
fn require_release_panics_only_on_a_debug_build() {
    require_release(false);
    let panicked = std::panic::catch_unwind(|| require_release(true)).is_err();
    assert!(panicked, "a debug build must refuse to run these bound tests");
}

/// One number of a /proc file of `pid`: the line `name` (with its colon) of `file`, KB.
fn field(pid: u32, file: &str, name: &str) -> Option<u64> {
    let t = std::fs::read_to_string(format!("/proc/{pid}/{file}")).ok()?;
    t.lines().find_map(|l| l.strip_prefix(name))?.split_whitespace().next()?.parse().ok()
}

/// Whether some process is still in the process group `pgid`.
fn group_has_members(pgid: u32) -> bool {
    std::fs::read_dir("/proc").unwrap().flatten().any(|e| {
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else { return false };
        let Some((_, rest)) = stat.rsplit_once(')') else { return false };
        let mut f = rest.split_whitespace();
        // After the command: state, ppid, pgrp.
        let (state, pgrp) = (f.next(), f.nth(1));
        state != Some("Z") && pgrp.and_then(|g| g.parse::<u32>().ok()) == Some(pgid)
    })
}

#[test]
fn the_group_scan_sees_a_live_member() {
    // SAFETY: getpgrp(2) has no preconditions.
    let own = unsafe { libc::getpgrp() } as u32;
    assert!(group_has_members(own), "this test's own group has at least this process");
    assert!(!group_has_members(u32::MAX - 1), "no process is in an unused group");
}

/// A fake `nmcli` answering the three steps with fictional data; `key_mgmt` is the profile's.
fn fake_nmcli(dir: &Path, key_mgmt: &str) {
    let body = format!(
        "case \"$*\" in\n*UUID,TYPE*) echo 'bbbb1111-2222-4333-8444-555555555555:802-11-wireless';;\n\
         *ssid*) printf 'Maison-Test\\nno\\n{key_mgmt}\\n0 (none)\\n\\n\\n';;\n\
         *-s*) echo 'fake-pass-1234';;\nesac"
    );
    fake_script(dir, "nmcli", &body);
}

/// The program started in a user namespace of its own, in its own process group.
fn start(sway: &Sway, bin: &Path) -> GroupChild {
    let path = format!("{}:{}", bin.display(), coreutils().display());
    let mut command = Command::new(build_sibling("alpheus-wifi-qr"));
    command
        .env_clear()
        .env("PATH", path)
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    // SAFETY: getuid(2) has no preconditions.
    let uid = unsafe { libc::getuid() };
    let map = std::ffi::CString::new(format!("{uid} {uid} 1")).unwrap();
    // SAFETY: prctl(2), unshare(2), open(2), write(2) and close(2) between fork and exec, all
    // async-signal-safe (the map is built before the fork): the card dies with the test even on a
    // SIGKILL, in a user namespace of its own.
    unsafe {
        command.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::unshare(libc::CLONE_NEWUSER) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            let fd = libc::open(c"/proc/self/uid_map".as_ptr(), libc::O_WRONLY);
            if fd < 0 || libc::write(fd, map.as_ptr().cast(), map.as_bytes().len()) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::close(fd);
            Ok(())
        });
    }
    GroupChild::spawn(&mut command)
}

/// The card up for `key_mgmt`, sampled for 2 s, then closed by Escape: its (PSS, peak) and the
/// proof that nothing is left.
fn run(name: &str, key_mgmt: &str) -> (u64, u64) {
    let sway = Sway::start_with_config(name, 1, "output * bg #808080 solid_color");
    std::fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
    let _keyboard = sway.keyboard();
    let dir = TempDir::new(&format!("alpheus-wifi-qr-{name}"));
    fake_nmcli(&dir.0, key_mgmt);
    let mut card = start(&sway, &dir.0);
    let pid = card.id();
    let (mut pss, mut peak) = (0, 0);
    // Every 10 ms for 2 s: the card maps and paints meanwhile (its drawing is wifi_qr_headless.rs's business).
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if let (Some(p), Some(h)) = (field(pid, "smaps_rollup", "Pss:"), field(pid, "status", "VmHWM:")) {
            (pss, peak) = (pss.max(p), peak.max(h));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(card.try_wait().unwrap().is_none(), "the card stays up until it is closed");
    assert!(wtype(&sway, &["-s", "200", "-k", "Escape"]).success());
    let end = Instant::now() + WITHIN;
    while card.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "the card never closed");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!process_alive(pid as i32), "the process is gone after the close");
    assert!(!group_has_members(pid), "its group is empty after the close");
    println!("alpheus-wifi-qr ({key_mgmt}): PSS {pss} KB, peak RSS {peak} KB");
    assert!(pss > 0 && peak > 0, "the card was sampled");
    (pss, peak)
}

#[test]
#[ignore = "release only, headless sway (nix develop)"]
fn pss_while_shown_is_bounded() {
    require_release(cfg!(debug_assertions));
    let (pss, peak) = run("wifi-qr-memory", "wpa-psk");
    assert!(pss <= PSS_MAX_KB, "PSS {pss} KB > {PSS_MAX_KB} KB");
    assert!(peak <= PEAK_MAX_KB, "peak RSS {peak} KB > {PEAK_MAX_KB} KB");
}

#[test]
#[ignore = "release only, headless sway (nix develop)"]
fn nothing_is_left_after_the_close() {
    require_release(cfg!(debug_assertions));
    // Escape on the code, then on a refusal (an enterprise network draws no code): `run` checks the
    // process and its group both times.
    run("wifi-qr-close", "wpa-psk");
    run("wifi-qr-refused", "wpa-eap");
}
