//! `Placed`, a screen already laid out, and the placements deduced from a layout.

use super::align::Align;
use super::placement::Placement;
use super::relation::{Relation, next_to};

/// A screen already laid out, for inference: logical coordinates and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub id: String,
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub size: (i32, i32),
}

/// Relation and alignment that exactly reproduce `s`'s position from `r`,
/// if one exists.
fn fits(s: &Placed, r: &Placed) -> Option<(Relation, Align)> {
    for rel in [Relation::RightOf, Relation::Below, Relation::LeftOf, Relation::Above] {
        for al in Align::ALL {
            if next_to((r.x, r.y), r.size, s.size, rel, al) == (s.x, s.y) {
                return Some((rel, al));
            }
        }
    }
    None
}

/// Placements that reproduce these coordinates. The origin is `origin` if
/// given, otherwise the screen at (0, 0), otherwise the topmost one (then
/// the leftmost). Each screen is placed against an already-placed neighbor
/// when a relation and an alignment exactly reproduce its position,
/// otherwise in absolute coordinates (offset from the origin). `avoid`: a
/// screen that nothing takes as a reference or as an origin (the one being
/// set). A disabled screen gets `Origin`, ignored by `resolve`.
pub fn deduce(screens: &[Placed], origin: Option<usize>, avoid: Option<usize>) -> Vec<Placement> {
    let mut out = vec![Placement::Origin; screens.len()];
    let enabled: Vec<usize> = (0..screens.len()).filter(|&i| screens[i].enabled).collect();
    let candidates: Vec<usize> = match enabled.iter().copied().filter(|&i| Some(i) != avoid).collect::<Vec<_>>() {
        v if v.is_empty() => enabled.clone(),
        v => v,
    };
    let Some(o) = origin.filter(|i| enabled.contains(i)).or_else(|| {
        candidates
            .iter()
            .copied()
            .find(|&i| (screens[i].x, screens[i].y) == (0, 0))
            .or_else(|| candidates.iter().copied().min_by_key(|&i| (screens[i].y, screens[i].x)))
    }) else {
        return out;
    };
    let mut placed = vec![o];
    loop {
        let mut progress = false;
        for &i in &enabled {
            if placed.contains(&i) {
                continue;
            }
            let found = placed.iter().filter(|&&r| Some(r) != avoid).find_map(|&r| fits(&screens[i], &screens[r]).map(|f| (r, f)));
            if let Some((r, (relation, align))) = found {
                out[i] = Placement::Relative { relation, reference: screens[r].id.clone(), align };
                placed.push(i);
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    for &i in &enabled {
        if !placed.contains(&i) {
            out[i] = Placement::Absolute { x: screens[i].x - screens[o].x, y: screens[i].y - screens[o].y };
        }
    }
    out
}
