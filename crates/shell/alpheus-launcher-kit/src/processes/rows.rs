//! The rows of the kill list, built from one snapshot or two.

use super::excluded::Excluded;
use super::proc_row::ProcRow;
use super::proc_sample::ProcSample;
use super::snapshot::clock_ticks_per_second;

/// The list: the processes of `now` that may be offered, in the order the box shows them.
///
/// Without `prev` the order is memory, largest first. With it, each row gets the CPU it used
/// since `prev` (a process absent from `prev`, or with another start time under the same pid, counts as
/// idle) and the order is CPU, then memory.
pub fn rows(prev: Option<&[ProcSample]>, now: &[ProcSample], excluded: &Excluded) -> Vec<ProcRow> {
    let ticks_per_second = clock_ticks_per_second() as f32;
    let mut out: Vec<ProcRow> = now
        .iter()
        .filter(|s| s.pid > 1 && !excluded.pids.contains(&s.pid) && !excluded.comms.contains(&s.name))
        .map(|s| ProcRow {
            pid: s.pid,
            start: s.start,
            name: s.name.clone(),
            cmdline: s.cmdline.clone(),
            rss_kb: s.rss_kb,
            cpu_pct: prev.map(|p| cpu_percent(p, s, ticks_per_second)),
        })
        .collect();
    out.sort_by(|a, b| {
        let by_cpu = b.cpu_pct.unwrap_or(0.0).total_cmp(&a.cpu_pct.unwrap_or(0.0));
        by_cpu.then(b.rss_kb.cmp(&a.rss_kb)).then(a.pid.cmp(&b.pid))
    });
    out
}

/// The share of one core `s` used since `prev` had it (0 when it is new or no time passed).
fn cpu_percent(prev: &[ProcSample], s: &ProcSample, ticks_per_second: f32) -> f32 {
    let Some(before) = prev.iter().find(|p| p.pid == s.pid && p.start == s.start) else { return 0.0 };
    let elapsed_cs = s.uptime_cs.saturating_sub(before.uptime_cs);
    if elapsed_cs == 0 {
        return 0.0;
    }
    let used = s.ticks.saturating_sub(before.ticks) as f32 / ticks_per_second;
    used / (elapsed_cs as f32 / 100.0) * 100.0
}
