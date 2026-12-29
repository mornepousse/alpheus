//! The memory of `alpheus-pinentry` with its card up, and nothing left after `BYE`. The pinentry runs
//! on the isolated headless sway, driven by the fake gpg-agent of `common/pinentry.rs`. Never a real
//! gpg-agent, card, key or session.
//!
//! The pinentry makes itself undumpable at start, which closes its `smaps_rollup` to the user's other
//! processes: it is started in a user namespace of its own, so this test (the namespace's owner) may
//! still read it (`FakeAgent::start_readable`).
//!
//! **Release only**, like `polkit_memory.rs`:
//! `nice -n 19 nix develop -c cargo test -q --release -p alpheus-guard-tests --test pinentry_memory -- --include-ignored --test-threads=1`

mod common;
#[path = "common/pinentry.rs"]
mod pinentry;

use common::{Sway, process_alive};
use pinentry::FakeAgent;
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(10);
/// The highest PSS while the card is up, KB: the first measurement plus 25 %, rounded up to the
/// half megabyte. First runs (2026-12-05, release, three times the same): 5,406 KB; 6,758 KB with the
/// 25 %, so 7 MB.
const PSS_MAX_KB: u64 = 7 * 1024;
/// The peak resident size (`VmHWM`), KB, on the same rule: 7,660 KB measured, 9,575 KB with the
/// 25 %, so 9.5 MB.
const PEAK_MAX_KB: u64 = 9 * 1024 + 512;

fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these bounds are tuned for the release binary — \
         nix develop -c cargo test --release -p alpheus-guard-tests --test pinentry_memory -- --include-ignored --test-threads=1"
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

#[test]
#[ignore = "release only, headless sway (nix develop)"]
fn card_memory_is_recorded_and_bye_leaves_nothing() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start_with_config("pinentry-memory", 1, "output * bg #808080 solid_color");
    std::fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
    let _keyboard = sway.keyboard();
    let mut agent = FakeAgent::start_readable(&sway.runtime, Some(&sway.wayland));
    let pid = agent.pid();
    agent.ask("SETDESC Please%20unlock%20the%20card%0ANumber:%201234", "OK");
    agent.ask("SETPROMPT PIN:", "OK");
    agent.send("GETPIN");
    let (mut pss, mut peak) = (0, 0);
    // Sampled every 10 ms for 2 s from the GETPIN: the card maps and paints meanwhile (its drawing is
    // pinentry_headless.rs's business).
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if let (Some(p), Some(h)) = (field(pid, "smaps_rollup", "Pss:"), field(pid, "status", "VmHWM:")) {
            (pss, peak) = (pss.max(p), peak.max(h));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    agent.ask("BYE", "ERR 83886179 Operation cancelled");
    agent.expect("OK", WITHIN);
    assert_eq!(agent.exit(WITHIN), Some(0));
    assert!(!process_alive(pid as i32), "nothing left after BYE");
    println!("alpheus-pinentry: PSS {pss} KB, peak RSS {peak} KB");
    assert!(pss > 0 && peak > 0, "the pinentry was sampled");
    assert!(pss <= PSS_MAX_KB, "PSS {pss} KB > {PSS_MAX_KB} KB");
    assert!(peak <= PEAK_MAX_KB, "peak RSS {peak} KB > {PEAK_MAX_KB} KB");
}
