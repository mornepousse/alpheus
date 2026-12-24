//! `EndArg`, how a timed `--dnd on` ends as typed, and the two options that give it.

use alpheus_common::launcher_ipc::verbs::dnd_end::{DND_MAX_SECS, DND_MIN_SECS};
pub use alpheus_common::local_time::wall_clock::parse_clock;

/// How a timed `--dnd on` ends, as typed: a length, or a local time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndArg {
    For(u32),
    Until(u32, u32),
}

/// `--for D` or `--until HH:MM`: parsed now (a bad value is a usage error), one of them only.
/// Where it belongs (`--dnd on`) is checked once every argument is read.
pub(super) fn set_end(slot: &mut Option<(&'static str, EndArg)>, flag: &'static str, value: &str) -> Result<(), String> {
    let arg = if flag == "--for" {
        EndArg::For(parse_duration(value).ok_or_else(|| format!("--for takes 1m to 24h, like 30m, 2h or 1h30m, not {value:?}"))?)
    } else {
        let (h, m) = parse_clock(value).ok_or_else(|| format!("--until takes a local time HH:MM, not {value:?}"))?;
        EndArg::Until(h, m)
    };
    if slot.is_some() {
        return Err("--for and --until do not go together".into());
    }
    *slot = Some((flag, arg));
    Ok(())
}

/// `<n>h`, `<n>m` or `<n>h<n>m` (digits only) in seconds, from `DND_MIN_SECS` to `DND_MAX_SECS`.
pub fn parse_duration(s: &str) -> Option<u32> {
    fn digits(s: &str) -> Option<u32> {
        if s.is_empty() || s.len() > 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    }
    let (hours, rest) = match s.split_once('h') {
        Some((h, rest)) => (digits(h)?, rest),
        None => (0, s),
    };
    let minutes = match (rest.strip_suffix('m'), rest.is_empty()) {
        (Some(m), _) => digits(m)?,
        (None, true) if s.contains('h') => 0,
        _ => return None,
    };
    let secs = hours.checked_mul(3600)?.checked_add(minutes.checked_mul(60)?)?;
    (DND_MIN_SECS..=DND_MAX_SECS).contains(&secs).then_some(secs)
}
