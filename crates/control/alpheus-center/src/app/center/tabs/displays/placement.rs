//! The Displays tab's placement, pure: how a choice reads, which panel fields show, the output labels.
//! It also holds the plans that switch an output on or keep the
//! others in place. Nothing here touches the `App`, a clock or the daemon.
//!
//! See: docs/features/displays.md.

use super::{Panel, PanelField, PlaceChoice};
use alpheus_ipc::displays::active::{Active, rotation_label};
use alpheus_ipc::displays::geometry::align::Align;
use alpheus_ipc::displays::geometry::placed::deduce;
use alpheus_ipc::displays::geometry::placement::Placement;
use alpheus_ipc::displays::geometry::relation::Relation;
use alpheus_ipc::displays::geometry::{Screen, logical_size, resolve};
use alpheus_ipc::displays::mode::Mode;
use alpheus_ipc::displays::output::{Output, short_from_description, short_names};
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::displays::profiles::placed;
use alpheus_ipc::displays::scale::Scale;
use alpheus_ipc::displays::step::Step;
use std::fmt::Write as _;
use std::time::Instant;

/// How a placement choice reads in the panel's Placement field.
pub fn place_label(p: PlaceChoice) -> &'static str {
    match p {
        PlaceChoice::Free => "current position",
        PlaceChoice::Origin => "origin",
        PlaceChoice::Rel(r) => r.label(),
    }
}

/// Visible panel fields, in order.
pub fn panel_fields(p: &Panel) -> Vec<PanelField> {
    let mut v = vec![PanelField::Mode, PanelField::Scale, PanelField::Rotation, PanelField::Place];
    if matches!(p.place, PlaceChoice::Rel(_)) {
        v.extend([PanelField::Reference, PanelField::Align]);
    }
    v.extend([PanelField::Cancel, PanelField::Apply]);
    v
}

/// The short name of the screen whose description is `desc`: its name in `labels` if it is among
/// `outs`, else a short name made from the description alone.
pub(super) fn label_of(outs: &[Output], labels: &[String], desc: &str) -> String {
    match outs.iter().position(|o| o.description == desc) {
        Some(i) => labels[i].clone(),
        None => short_from_description(desc),
    }
}

/// Each output's placement, in plain words, for the list: "origin", "right
/// of Alpha", "below Alpha, centered", "position 0, 1080".
pub fn placement_labels(outs: &[Output]) -> Vec<String> {
    let labels = short_names(outs);
    deduce(&placed(outs), None, None)
        .into_iter()
        .zip(outs)
        .map(|(p, o)| match (&o.active, p) {
            (None, _) => String::new(),
            (Some(_), Placement::Origin) => "origin".into(),
            (Some(_), Placement::Relative { relation, reference, align }) => {
                let mut s = format!("{} {}", relation.label(), label_of(outs, &labels, &reference));
                if align != Align::Start {
                    let _ = write!(s, ", {}", align.label(relation));
                }
                s
            }
            (Some(a), Placement::Absolute { .. }) => format!("position {}, {}", a.x, a.y),
        })
        .collect()
}

/// Rightmost screen (largest right edge) among the enabled ones.
pub(super) fn rightmost(outs: &[Output], except: usize) -> Option<usize> {
    let mut best: Option<(usize, i32)> = None;
    for (j, o) in outs.iter().enumerate() {
        let Some(a) = &o.active else { continue };
        if j == except {
            continue;
        }
        let right = a.x + logical_size(a.mode, a.scale, a.transform).0;
        // Among screens with the same right edge, the last one wins.
        let is_better = match best {
            Some((_, best_right)) => right >= best_right,
            None => true,
        };
        if is_better {
            best = Some((j, right));
        }
    }
    best.map(|(j, _)| j)
}

/// Screens for the geometry engine: each at its current (absolute) place.
pub(super) fn screens_as_is(outs: &[Output], labels: &[String]) -> Vec<Screen> {
    outs.iter()
        .zip(labels)
        .map(|(o, l)| match &o.active {
            Some(a) => Screen {
                id: o.description.clone(),
                label: l.clone(),
                enabled: true,
                size: logical_size(a.mode, a.scale, a.transform),
                placement: Placement::Absolute { x: a.x, y: a.y },
            },
            None => Screen { id: o.description.clone(), label: l.clone(), enabled: false, size: (0, 0), placement: Placement::Origin },
        })
        .collect()
}

/// Targeted settings: output `i` receives `own`; the other enabled ones
/// keep their mode, scale and rotation, at their new position.
pub(super) fn targets(outs: &[Output], pos: Vec<Option<(i32, i32)>>, i: usize, own: (Mode, Scale, u8)) -> Vec<(String, Option<Active>)> {
    outs.iter()
        .enumerate()
        .zip(pos)
        .map(|((j, o), pos)| {
            let active = match pos {
                Some((x, y)) if j == i => Some(Active { mode: own.0, x, y, scale: own.1, transform: own.2 }),
                Some((x, y)) => o.active.clone().map(|a| Active { x, y, ..a }),
                None => None,
            };
            (o.name.clone(), active)
        })
        .collect()
}

/// Enable output `i`: its first mode (Hyprland's preferred one), scale 1,
/// to the right of the rightmost screen, aligned at the top; the others
/// don't move.
pub(super) fn enable_plan(outs: &[Output], i: usize) -> Result<Plan, String> {
    let mode = outs[i].modes.first().copied().ok_or("no known mode")?;
    let labels = short_names(outs);
    let mut screens = screens_as_is(outs, &labels);
    screens[i].enabled = true;
    screens[i].size = logical_size(mode, Scale::ONE, 0);
    screens[i].placement = match rightmost(outs, i) {
        Some(j) => Placement::Relative { relation: Relation::RightOf, reference: outs[j].description.clone(), align: Align::Start },
        None => Placement::Origin,
    };
    let pos = resolve(&screens).map_err(|e| e.to_string())?;
    let pos = kept_in_place(outs, &screens, pos, i);
    Ok(Plan::between(outs, &targets(outs, pos, i, (mode, Scale::ONE, 0))))
}

/// Is `j` placed, step by step, against screen `i`?
pub(super) fn follows(screens: &[Screen], mut j: usize, i: usize) -> bool {
    for _ in 0..screens.len() {
        if j == i {
            return true;
        }
        let Placement::Relative { reference, .. } = &screens[j].placement else { return false };
        let Some(r) = screens.iter().position(|s| s.id == *reference) else { return false };
        j = r;
    }
    false
}

/// Where screen `j` is now, and where the solver put it, or None if it is off.
pub(super) fn current_and_solved(outs: &[Output], pos: &[Option<(i32, i32)>], j: usize) -> Option<((i32, i32), (i32, i32))> {
    let active = outs[j].active.as_ref()?;
    let solved = pos[j]?;
    Some(((active.x, active.y), solved))
}

/// `resolve` re-anchors the whole set at (0, 0); on a live screen, we
/// translate back so nothing moves without reason: an enabled output that
/// wasn't adjusted, and that doesn't follow the adjusted output `i`, keeps
/// its current position; if there is none, the adjusted output keeps its
/// own. Then never a negative coordinate.
pub(super) fn kept_in_place(outs: &[Output], screens: &[Screen], mut pos: Vec<Option<(i32, i32)>>, i: usize) -> Vec<Option<(i32, i32)>> {
    // The anchor: the first screen that is enabled, was not adjusted and does not follow the adjusted
    // one, as (where it is now, where the solver put it); if there is none, the adjusted screen itself.
    let mut anchor = None;
    for j in 0..outs.len() {
        if j != i && !follows(screens, j, i) {
            anchor = current_and_solved(outs, &pos, j);
            // The first one found stays: a later screen that is off would reset the anchor to None.
            if anchor.is_some() {
                break;
            }
        }
    }
    if anchor.is_none() {
        anchor = current_and_solved(outs, &pos, i);
    }
    if let Some(((cx, cy), (nx, ny))) = anchor {
        for p in pos.iter_mut().flatten() {
            *p = (p.0 + cx - nx, p.1 + cy - ny);
        }
    }
    // Never a negative coordinate: only on the axis that overflows does the
    // whole set slide so the minimum is 0 (a screen placed left of or above
    // everything else legitimately pushes the others).
    let min_x = pos.iter().flatten().map(|p| p.0).min().unwrap_or(0).min(0);
    let min_y = pos.iter().flatten().map(|p| p.1).min().unwrap_or(0).min(0);
    for p in pos.iter_mut().flatten() {
        *p = (p.0 - min_x, p.1 - min_y);
    }
    pos
}

/// Line of a trial's summary.
pub(super) fn describe_step(s: &Step, outs: &[Output], labels: &[String]) -> String {
    let label = match outs.iter().position(|o| o.name == s.output) {
        Some(i) => labels[i].clone(),
        None => s.output.clone(),
    };
    match &s.active {
        None => format!("{label}: off"),
        Some(a) => {
            format!("{label}: {}, scale {}, {}, position {}, {}", a.mode.label(), a.scale.label(), rotation_label(a.transform), a.x, a.y)
        }
    }
}

/// Whole seconds left before `deadline`, rounded up.
pub(super) fn remaining(deadline: Instant, now: Instant) -> u64 {
    deadline.saturating_duration_since(now).as_millis().div_ceil(1000) as u64
}

/// `idx` moved by `dir` and wrapped round inside `len` entries (an empty list counts as one).
pub(super) fn wrap(idx: usize, dir: i32, len: usize) -> usize {
    (idx as i32 + dir).rem_euclid(len.max(1) as i32) as usize
}
