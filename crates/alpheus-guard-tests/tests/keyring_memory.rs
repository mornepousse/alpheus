//! The memory of `alpheus-keyring-prompt` with its card up, and nothing left after the idle delay.
//! The program runs on the isolated headless sway and a private dbus-daemon, driven by the fake gcr
//! client of `common/gcr_client.rs`. Never a real gcr, keyring or password.
//!
//! Like the pinentry, the program makes itself undumpable at start, which closes its `smaps_rollup`
//! to the user's other processes: it is started in a user namespace of its own, so this test (the
//! namespace's owner) may still read it.
//!
//! **Release only**, like `pinentry_memory.rs`:
//! `nice -n 19 nix develop -c cargo test -q --release -p alpheus-guard-tests --test keyring_memory -- --include-ignored --test-threads=1`

mod common;
#[path = "common/gcr_client.rs"]
mod gcr_client;

use alpheus_keyring_prompt::wire::bus::SYSTEM_PROMPTER;
use common::polkit::{build_sibling, coreutils};
use common::{GroupChild, Peer, PrivateBus, Sway, cpu_ticks, process_alive};
use gcr_client::{Client, props};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(10);
/// The program's idle delay (`app::IDLE`).
const IDLE: Duration = Duration::from_secs(5);
/// The highest PSS while the card is up, KB: the first measurement plus 25 %, rounded up to the
/// half megabyte. First run (2026-12-05, release): 6,050 KB; 7,563 KB with the 25 %, so 7.5 MB.
const PSS_MAX_KB: u64 = 7 * 1024 + 512;
/// The peak resident size (`VmHWM`), KB, on the same rule: 8,836 KB measured, 11,045 KB with the 25 %, so 11 MB.
const PEAK_MAX_KB: u64 = 11 * 1024;

fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these bounds are tuned for the release binary — \
         nix develop -c cargo test --release -p alpheus-guard-tests --test keyring_memory -- --include-ignored --test-threads=1"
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

/// Voluntary and involuntary context switches of the main thread: any wake-up of the program shows.
fn switches(pid: u32) -> u64 {
    ["voluntary_ctxt_switches:", "nonvoluntary_ctxt_switches:"].iter().map(|n| field(pid, "status", n).expect("status line")).sum()
}

fn ticks(pid: u32) -> u64 {
    cpu_ticks(&std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap())
}

#[test]
#[ignore = "release only, headless sway and private dbus-daemon (nix develop)"]
fn card_memory_is_recorded_and_the_idle_exit_leaves_nothing() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start_with_config("keyring-memory", 1, "output * bg #808080 solid_color");
    std::fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
    let _keyboard = sway.keyboard();
    let bus = PrivateBus::start("keyring-memory");
    let mut command = Command::new(build_sibling("alpheus-keyring-prompt"));
    command
        .env_clear()
        .env("PATH", coreutils())
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    // Unlike the pinentry, the program talks to a bus that authenticates its uid: the namespace maps
    // the user's own uid to itself, so the bus still sees it.
    // SAFETY: getuid(2) has no preconditions.
    let uid = unsafe { libc::getuid() };
    let map = std::ffi::CString::new(format!("{uid} {uid} 1")).unwrap();
    // SAFETY: prctl(2), unshare(2), open(2), write(2) and close(2) between fork and exec, all
    // async-signal-safe (the map is built before the fork): the program dies with the test even on a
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
    let mut prompt = GroupChild::spawn(&mut command);
    let pid = prompt.id();
    let peer = Peer::connect(&bus);
    let end = Instant::now() + WITHIN;
    loop {
        let m = dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner")
            .unwrap()
            .append1(SYSTEM_PROMPTER);
        if peer.call(m).ok().and_then(|r| r.read1::<bool>().ok()) == Some(true) {
            break;
        }
        assert!(Instant::now() < end, "the prompter never took its name");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut client = Client::new(&bus.address, 1);
    client.begin().expect("BeginPrompting");
    assert_eq!(client.ready().0, "");
    client.perform("password", props(&[("message", "Unlock"), ("description", "Keyring Default")])).unwrap();
    let (mut pss, mut peak) = (0, 0);
    // Sampled every 10 ms for 2 s from the prompt: the card maps and paints meanwhile (its drawing is
    // keyring_prompt_headless.rs's business).
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if let (Some(p), Some(h)) = (field(pid, "smaps_rollup", "Pss:"), field(pid, "status", "VmHWM:")) {
            (pss, peak) = (pss.max(p), peak.max(h));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    client.stop().expect("StopPrompting");
    let stopped = Instant::now();
    client.done();
    // Idle before the exit: the card is gone, the timer is armed, and nothing runs until it fires.
    std::thread::sleep(Duration::from_millis(500));
    let (before, woke) = (ticks(pid), switches(pid));
    std::thread::sleep((stopped + IDLE).checked_sub(Duration::from_millis(1000)).unwrap().saturating_duration_since(Instant::now()));
    let after = ticks(pid);
    assert!(prompt.try_wait().unwrap().is_none(), "the prompter waits for the next caller");
    assert_eq!(after, before, "CPU ticks at idle before the exit");
    assert_eq!(switches(pid), woke, "the prompter was scheduled at idle before the exit");
    let end = stopped + IDLE + Duration::from_secs(2);
    while prompt.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "the prompter never exited");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!process_alive(pid as i32), "nothing left after the idle delay");
    drop(prompt);
    println!("alpheus-keyring-prompt: PSS {pss} KB, peak RSS {peak} KB");
    assert!(pss > 0 && peak > 0, "the prompt was sampled");
    assert!(pss <= PSS_MAX_KB, "PSS {pss} KB > {PSS_MAX_KB} KB");
    assert!(peak <= PEAK_MAX_KB, "peak RSS {peak} KB > {PEAK_MAX_KB} KB");
}
