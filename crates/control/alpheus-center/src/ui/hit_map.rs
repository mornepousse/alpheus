//! `HitMap`, the regions of one drawn screen: what the drawing records and the mouse looks up.

use super::hit::Target;
use ratatui::layout::Rect;

/// The regions of one drawn screen, oldest first.
#[derive(Debug, Clone, Default)]
pub struct HitMap {
    regions: Vec<(Rect, Target)>,
}

impl HitMap {
    /// Records a region; an empty one is dropped.
    pub fn push(&mut self, r: Rect, t: Target) {
        if r.width > 0 && r.height > 0 {
            self.regions.push((r, t));
        }
    }

    /// The region under (`x`, `y`): the most recently pushed that holds the point. The right and
    /// bottom edges are outside.
    pub fn at(&self, x: u16, y: u16) -> Option<(Rect, Target)> {
        self.regions.iter().rev().find(|(r, _)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()).copied()
    }

    /// The region of the most recently pushed `t`, if any.
    pub fn find(&self, t: Target) -> Option<Rect> {
        self.regions.iter().rev().find(|(_, u)| *u == t).map(|(r, _)| *r)
    }
}
