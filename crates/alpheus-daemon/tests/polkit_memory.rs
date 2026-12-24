//! The memory and wake-ups of the polkit agent (docs/features/polkit.md): the resident at rest, the
//! resident after a request, and the peak of the real prompt. The resident runs against the private
//! bus and fake polkitd of `support/polkit.rs`; the prompt on the isolated headless sway, with a fake
//! helper script. Never a real polkitd, helper, password or session.
//!
//! **Release only**, like `memory.rs` and `launch_memory.rs`: `require_release` panics with the
//! command if it's missing. The binaries are this tree's release builds (or the ones
//! `ALPHEUS_POLKIT_UNDER_TEST` / `ALPHEUS_POLKIT_PROMPT_UNDER_TEST` name):
//! `nice -n 19 nix develop -c cargo test -q --release -p alpheus-daemon --test polkit_memory -- --ignored --test-threads=1`
//!
//! The resident's bounds are those of docs/features/polkit.md, "What it costs" (2048 KB anonymous, 5120 KB PSS, one thread, no wake-up);
//! the prompt's follow the `launch_memory.rs` rule: about twice the highest of three runs, rounded up
//! to the megabyte (docs/measurements.md "The polkit agent" gives the runs).

mod common;

use alpheus_common::polkit_request::request::{Request, encode};
use alpheus_common::polkit_request::{identity::Identity, probe::HelperPaths};
use common::polkit::{FakeAuthority, build_sibling, coreutils, fake_prompt, fake_script, start_agent};
use common::{GroupChild, PrivateBus, Sway, TempDir, cpu_ticks, wtype};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(10);
/// The resident's anonymous memory at rest, KB (docs/features/polkit.md, "What it costs").
const RESIDENT_ANON_MAX_KB: u64 = 2048;
/// The resident's PSS at rest, KB (docs/features/polkit.md, "What it costs").
const RESIDENT_PSS_MAX_KB: u64 = 5120;
/// What 200 answered requests may leave behind in the resident's anonymous memory, KB.
const LEAK_MAX_KB: u64 = 64;
/// First bound of the prompt's highest PSS, KB: twice the highest of the first three runs (see
/// docs/measurements.md), rounded up to the MB.
const PROMPT_PSS_MAX_KB: u64 = 10 * 1024;
/// First bound of the prompt's peak resident size (`VmHWM`), KB, on the same rule.
const PROMPT_PEAK_MAX_KB: u64 = 16 * 1024;
/// The least peak resident size a sample of the running prompt shows, KB.
const SAMPLED_PEAK_MIN_KB: u64 = 2 * 1024;

fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these bounds are tuned for the release binaries — \
         nix develop -c cargo test --release -p alpheus-daemon --test polkit_memory -- --ignored --test-threads=1"
    );
}

#[test]
fn require_release_panics_only_on_a_debug_build() {
    require_release(false);
    let panicked = std::panic::catch_unwind(|| require_release(true)).is_err();
    assert!(panicked, "a debug build must refuse to run these bound tests");
}

/// One number of a /proc file of `pid`: the line `name` (with its colon) of `file`, KB or count.
fn field(pid: u32, file: &str, name: &str) -> Option<u64> {
    let t = std::fs::read_to_string(format!("/proc/{pid}/{file}")).ok()?;
    t.lines().find_map(|l| l.strip_prefix(name))?.split_whitespace().next()?.parse().ok()
}

fn field_or_panic(pid: u32, file: &str, name: &str) -> u64 {
    field(pid, file, name).unwrap_or_else(|| panic!("{name} of {file} is readable"))
}

/// Voluntary plus involuntary context switches: every time the thread was scheduled out.
fn all_switches(pid: u32) -> u64 {
    field_or_panic(pid, "status", "voluntary_ctxt_switches:") + field_or_panic(pid, "status", "nonvoluntary_ctxt_switches:")
}

fn ticks(pid: u32) -> u64 {
    cpu_ticks(&std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap())
}

/// A bus, a fake polkitd, a fake prompt and the registered resident.
struct Rig {
    // The agent goes first, then polkitd, then the bus.
    agent: GroupChild,
    authority: FakeAuthority,
    name: String,
    _dir: TempDir,
    _bus: PrivateBus,
}

fn rig(test: &str, prompt_body: &str) -> Rig {
    let bus = PrivateBus::start(test);
    let dir = TempDir::new(&format!("alpheus-polkit-{test}"));
    let authority = FakeAuthority::start(&bus, false);
    let prompt = fake_prompt(&dir.0, prompt_body);
    let agent = start_agent(&bus, &prompt, true);
    let name = authority.registered(WITHIN).expect("the agent registers");
    Rig { agent, authority, name, _dir: dir, _bus: bus }
}

#[test]
#[ignore = "release only, private dbus-daemon (nix develop)"]
fn resident_at_rest_is_small_and_asleep() {
    require_release(cfg!(debug_assertions));
    let r = rig("memory-rest", "exit 0");
    let pid = r.agent.id();
    std::thread::sleep(Duration::from_secs(1));
    let anon = field_or_panic(pid, "smaps_rollup", "Anonymous:");
    let pss = field_or_panic(pid, "smaps_rollup", "Pss:");
    let threads = field_or_panic(pid, "status", "Threads:");
    let (switches, cpu) = (all_switches(pid), ticks(pid));
    std::thread::sleep(Duration::from_secs(10));
    let (switches_after, cpu_after) = (all_switches(pid), ticks(pid));
    println!("alpheus-polkit at rest: Anonymous {anon} KB, PSS {pss} KB, {threads} thread(s)");
    assert!(anon <= RESIDENT_ANON_MAX_KB, "anonymous {anon} KB > {RESIDENT_ANON_MAX_KB} KB");
    assert!(pss <= RESIDENT_PSS_MAX_KB, "PSS {pss} KB > {RESIDENT_PSS_MAX_KB} KB");
    assert_eq!(threads, 1, "the resident has no thread but its own");
    assert_eq!(switches_after, switches, "the resident was scheduled in 10 s at rest");
    assert_eq!(cpu_after, cpu, "the resident used CPU in 10 s at rest");
}

/// Requests answered one after the other in the leak test: 200 requests make a leak of a few
/// hundred bytes each show as tens of pages, which one request (4 KB pages) never would.
const REQUESTS: usize = 200;

fn request_answered(r: &Rig, n: usize) {
    let rx = r.authority.begin(&r.name, &format!("cookie-memory-{n}"), &[("unix-user", "uid", 1000)]);
    assert_eq!(rx.recv_timeout(WITHIN).expect("polkitd gets one reply"), Ok(()));
}

#[test]
#[ignore = "release only, private dbus-daemon (nix develop)"]
fn resident_memory_after_a_prompt_equals_before() {
    require_release(cfg!(debug_assertions));
    let r = rig("memory-after", "exit 0");
    let pid = r.agent.id();
    // One warm-up request first: the first one grows the heap once, whatever a request keeps.
    request_answered(&r, 0);
    std::thread::sleep(Duration::from_secs(1));
    let before = field_or_panic(pid, "smaps_rollup", "Anonymous:");
    for n in 1..=REQUESTS {
        request_answered(&r, n);
    }
    std::thread::sleep(Duration::from_millis(500));
    let after = field_or_panic(pid, "smaps_rollup", "Anonymous:");
    println!("alpheus-polkit after {REQUESTS} requests: Anonymous {before} KB before, {after} KB after");
    assert!(
        after.saturating_sub(before) <= LEAK_MAX_KB,
        "{REQUESTS} requests left {} KB (> {LEAK_MAX_KB} KB)",
        after.saturating_sub(before)
    );
}

fn prompt_binary() -> PathBuf {
    match std::env::var_os("ALPHEUS_POLKIT_PROMPT_UNDER_TEST") {
        Some(path) => PathBuf::from(path),
        None => build_sibling("alpheus-polkit-prompt"),
    }
}

/// The prompt in its own process group on `sway`, the request on its stdin. It makes itself
/// undumpable at start, which closes its `smaps_rollup` to the user's other processes: it runs in a
/// user namespace of its own, so this test (the namespace's owner) may still read it, as
/// `pinentry_memory.rs` does.
fn spawn_prompt(sway: &Sway, request: &Request) -> GroupChild {
    let mut command = Command::new(prompt_binary());
    command
        .env_clear()
        .env("PATH", coreutils())
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    // SAFETY: prctl(2) and unshare(2) between fork and exec, both async-signal-safe: the prompt dies
    // with the test even on a SIGKILL, in a user namespace of its own.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::unshare(libc::CLONE_NEWUSER) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = GroupChild::spawn(&mut command);
    let mut pipe = child.stdin.take().unwrap();
    let _ = pipe.write_all(&encode(request));
    child
}

fn helper(dir: &Path) -> PathBuf {
    fake_script(dir, "helper", "read cookie\nprintf '%s\\n' 'PAM_PROMPT_ECHO_OFF Password: '\nread answer\necho FAILURE")
}

#[test]
#[ignore = "release only, headless sway (nix develop)"]
fn prompt_peak_is_recorded() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start_with_config("polkit-memory-prompt", 1, "output * bg #808080 solid_color");
    std::fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
    let dir = TempDir::new("alpheus-polkit-memory-prompt");
    let _keyboard = sway.keyboard();
    // SAFETY: getuid has no preconditions and cannot fail.
    let me = unsafe { libc::getuid() };
    let request = Request {
        cookie: "cookie-for-the-tests".into(),
        message: "Run a fictional action".into(),
        identities: vec![Identity::User(me)],
        helper: HelperPaths { socket: None, setuid: Some(helper(&dir.0)) },
    };
    let mut prompt = spawn_prompt(&sway, &request);
    let pid = prompt.id();
    let (mut pss, mut peak) = (0, 0);
    // Sampled every 10 ms for 2 s from the spawn. Drawing is not checked here: polkit_prompt_headless.rs
    // covers the card and the dim; this test only reads the prompt's memory while it runs.
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        assert!(prompt.try_wait().unwrap().is_none(), "the prompt exited before Esc");
        if let (Some(p), Some(h)) = (field(pid, "smaps_rollup", "Pss:"), field(pid, "status", "VmHWM:")) {
            (pss, peak) = (pss.max(p), peak.max(h));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(wtype(&sway, &["-s", "200", "-k", "Escape"]).success());
    let end = Instant::now() + WITHIN;
    while prompt.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "Esc did not end the prompt");
        std::thread::sleep(Duration::from_millis(10));
    }
    println!("alpheus-polkit-prompt: PSS {pss} KB, peak RSS {peak} KB");
    // A sample taken before the exec or the hardening alone reads a few hundred KB: the program
    // with its fonts and card is megabytes.
    assert!(pss > 0 && peak >= SAMPLED_PEAK_MIN_KB, "the prompt itself was sampled (peak {peak} KB)");
    assert!(pss <= PROMPT_PSS_MAX_KB, "PSS {pss} KB > {PROMPT_PSS_MAX_KB} KB");
    assert!(peak <= PROMPT_PEAK_MAX_KB, "peak RSS {peak} KB > {PROMPT_PEAK_MAX_KB} KB");
}
