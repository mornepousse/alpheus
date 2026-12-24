//! Geometry (pure, no call): relative placements ↔ absolute coordinates.
//! Logical size = mode ÷ scale, width and height swapped for rotations 1,
//! 3, 5 and 7. The origin is laid at (0, 0), then the whole layout is
//! shifted so that no coordinate is negative (top-left corner at (0, 0)).
//!
//! Never:
//! - call anything: the daemon reads the screens and applies a configuration, and these only
//!   compute (`the_daemon_only_reads_from_the_compositor` holds the one place that writes);
//! - identify a screen by its connector: it is matched by its identity, which survives a replug
//!   (docs/decisions.md, "A DisplayLink screen is told from the DRM directory, once per screen
//!   name").
//!
//! See: docs/features/displays.md, docs/features/control-center.md (the Displays tab).

pub mod align;
pub mod error;
pub mod placed;
pub mod placement;
pub mod relation;

use super::mode::Mode;
use super::output::short_from_description;
use super::scale::Scale;
use relation::next_to;

// Re-exported for the control center's `app/displays/mod.rs`, which names them all: with a line per file its imports
// took it to 809 lines for a ceiling of 800 (`size_ceiling::no_production_file_exceeds_its_ceiling`). Other callers
// name the file.
pub use align::Align;
pub use error::GeoError;
pub use placed::deduce;
pub use placement::Placement;
pub use relation::Relation;

/// A screen for the computation: `id` = description (stable), `label` =
/// short name (messages), `size` = logical size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub size: (i32, i32),
    pub placement: Placement,
}

struct Solver<'a> {
    screens: &'a [Screen],
    pos: Vec<Option<(i32, i32)>>,
    /// 0: to place, 1: in progress (cycle detection), 2: placed.
    state: Vec<u8>,
}

impl Solver<'_> {
    fn place(&mut self, i: usize) -> Result<(i32, i32), GeoError> {
        let s = &self.screens[i];
        match self.state[i] {
            2 => return Ok(self.pos[i].unwrap_or((0, 0))),
            1 => return Err(GeoError::Cycle(s.label.clone())),
            _ => {}
        }
        self.state[i] = 1;
        let p = match &s.placement {
            Placement::Origin => (0, 0),
            Placement::Absolute { x, y } => (*x, *y),
            Placement::Relative { relation, reference, align } => {
                let missing = || GeoError::MissingReference { screen: s.label.clone(), reference: label_of(self.screens, reference) };
                let r = self.screens.iter().position(|o| o.id == *reference).ok_or_else(missing)?;
                if !self.screens[r].enabled {
                    return Err(GeoError::DisabledReference { screen: s.label.clone(), reference: self.screens[r].label.clone() });
                }
                let rp = self.place(r)?;
                next_to(rp, self.screens[r].size, s.size, *relation, *align)
            }
        };
        self.state[i] = 2;
        self.pos[i] = Some(p);
        Ok(p)
    }
}

/// Logical size: mode ÷ scale, rounded; axes swapped at 90° and 270°.
pub fn logical_size(mode: Mode, scale: Scale, transform: u8) -> (i32, i32) {
    let div = |px: u32| (f64::from(px) * 1000.0 / f64::from(scale.0.max(1))).round() as i32;
    let (w, h) = (div(mode.width), div(mode.height));
    if transform % 2 == 1 { (h, w) } else { (w, h) }
}

fn label_of(screens: &[Screen], id: &str) -> String {
    screens.iter().find(|s| s.id == id).map_or_else(|| short_from_description(id), |s| s.label.clone())
}

/// Absolute coordinates of the enabled screens, in `screens`'s order
/// (`None` for a disabled screen). Refused: no active screen, two origins,
/// missing or disabled reference, cycle, overlap.
pub fn resolve(screens: &[Screen]) -> Result<Vec<Option<(i32, i32)>>, GeoError> {
    let enabled: Vec<usize> = (0..screens.len()).filter(|&i| screens[i].enabled).collect();
    if enabled.is_empty() {
        return Err(GeoError::NoScreen);
    }
    let origins: Vec<usize> = enabled.iter().copied().filter(|&i| screens[i].placement == Placement::Origin).collect();
    if let [a, b, ..] = origins[..] {
        return Err(GeoError::TwoOrigins(screens[a].label.clone(), screens[b].label.clone()));
    }
    let mut solver = Solver { screens, pos: vec![None; screens.len()], state: vec![0; screens.len()] };
    for &i in &enabled {
        solver.place(i)?;
    }
    let mut pos = solver.pos;
    // No negative coordinate: the top-left corner of the whole set at (0, 0).
    let min_x = enabled.iter().filter_map(|&i| pos[i]).map(|p| p.0).min().unwrap_or(0);
    let min_y = enabled.iter().filter_map(|&i| pos[i]).map(|p| p.1).min().unwrap_or(0);
    for p in pos.iter_mut().flatten() {
        *p = (p.0 - min_x, p.1 - min_y);
    }
    for (n, &i) in enabled.iter().enumerate() {
        for &j in &enabled[n + 1..] {
            let (Some((ax, ay)), Some((bx, by))) = (pos[i], pos[j]) else { continue };
            let ((aw, ah), (bw, bh)) = (screens[i].size, screens[j].size);
            if ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah {
                return Err(GeoError::Overlap(screens[i].label.clone(), screens[j].label.clone()));
            }
        }
    }
    Ok(pos)
}
