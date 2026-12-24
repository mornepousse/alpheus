//! The time `Ranker::rank_symbols` takes for one keystroke over every table, Nerd included. It sits
//! here and not in `tests/cpu/` because the daemon is a binary, so only a unit test reaches the ranker.

use crate::matching::ranker::Ranker;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The X230t runs the daemon about three times slower than pc-simu (`tests/common/cpu.rs`).
const X230T_FACTOR: u32 = 3;

/// What one keystroke may take on pc-simu: 4 ms on the X230t.
const KEYSTROKE_MAX: Duration = Duration::from_micros(4_000 / X230T_FACTOR as u64);

const RUNS: usize = 21;

/// The median of `RUNS` rankings of `needle` (the first run, cold, is one of them).
fn median_of_runs(ranker: &mut Ranker, needle: &str) -> Duration {
    let frecency = HashMap::new();
    let mut times: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            let hits = ranker.rank_symbols(needle, 10, true, &frecency);
            let took = start.elapsed();
            std::hint::black_box(hits);
            took
        })
        .collect();
    times.sort();
    times[RUNS / 2]
}

/// Refuses a debug build, several times slower than the one that ships.
fn require_release(debug_assertions: bool) {
    assert!(!debug_assertions, "run with --release: the budget is tuned for the release build");
}

/// Every prefix of `fleche`, then `arrow`, `nf heart` and `c`, with `nerd` on and ten rows.
#[test]
#[ignore = "release timing"]
fn ranking_one_symbol_keystroke() {
    require_release(cfg!(debug_assertions));
    let mut ranker = Ranker::new();
    let mut needles: Vec<String> = (1..=6).map(|n| "fleche"[..n].to_string()).collect();
    needles.extend(["arrow", "nf heart", "c"].map(String::from));
    let mut worst = Duration::ZERO;
    for needle in &needles {
        let median = median_of_runs(&mut ranker, needle);
        println!("cpu symbols: {needle:?} median {:.2} ms", median.as_secs_f64() * 1e3);
        worst = worst.max(median);
    }
    println!("cpu symbols: worst keystroke {:.2} ms", worst.as_secs_f64() * 1e3);
    assert!(worst <= KEYSTROKE_MAX, "worst keystroke {worst:?} > {KEYSTROKE_MAX:?} (4 ms on the X230t) — report, never raise");
}
