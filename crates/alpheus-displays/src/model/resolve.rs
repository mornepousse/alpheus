//! The mode of a head a wish names, in whole Hz, and the mode a DisplayLink head over the cap is
//! lowered to.

use super::head::{DISPLAYLINK_MAX_MHZ, Head};
use super::head_mode::{HeadMode, hz, sane};
use alpheus_common::displays::mode::Mode;

/// Highest mode under the DisplayLink cap: of `size` if any, else (any size)
/// the preferred one, else the largest area, then the highest rate.
fn lowered(head: &Head, size: (i32, i32)) -> Option<usize> {
    let under = |(_, m): &(usize, &HeadMode)| sane(m) && m.mhz <= DISPLAYLINK_MAX_MHZ;
    let sized = head.modes.iter().enumerate().filter(under).filter(|(_, m)| (m.width, m.height) == size);
    if let Some((i, _)) = sized.max_by_key(|(_, m)| m.mhz) {
        return Some(i);
    }
    let any = || head.modes.iter().enumerate().filter(under);
    any()
        .find(|(_, m)| m.preferred)
        .or_else(|| any().max_by_key(|(_, m)| (i64::from(m.width) * i64::from(m.height), m.mhz)))
        .map(|(i, _)| i)
}

/// Mode of the head that `want` names: same size, same rounded Hz; the
/// current one first, then the preferred, then the highest. Above the
/// DisplayLink cap, the highest mode under it (of that size, else of any
/// size, the preferred first).
pub fn resolve_mode(head: &Head, want: Mode) -> Option<usize> {
    let same_size = |m: &HeadMode| sane(m) && m.width as u32 == want.width && m.height as u32 == want.height;
    if head.displaylink && i64::from(want.refresh) * 1000 > i64::from(DISPLAYLINK_MAX_MHZ) {
        return lowered(head, (want.width as i32, want.height as i32));
    }
    let mut hits = head
        .modes
        .iter()
        .enumerate()
        .filter(|(_, m)| same_size(m) && hz(m.mhz) == want.refresh && !head.capped(m))
        .map(|(i, _)| i)
        .peekable();
    hits.peek()?;
    let hits: Vec<usize> = hits.collect();
    head.current
        .filter(|c| hits.contains(c))
        .or_else(|| hits.iter().copied().find(|&i| head.modes[i].preferred))
        .or_else(|| hits.iter().copied().max_by_key(|&i| head.modes[i].mhz))
}

/// For a DisplayLink head whose current mode is over the cap: the mode to
/// lower it to.
pub fn over_cap(head: &Head) -> Option<usize> {
    let cur = head.modes.get(head.current?)?;
    if !head.capped(cur) {
        return None;
    }
    // Straight to the cap branch: a rate of 120.0 to 120.5 Hz rounds to 120.
    lowered(head, (cur.width, cur.height))
}
