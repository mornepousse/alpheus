//! `Scale`, an output's scale in thousandths.

/// Scale in thousandths (1.25 → 1250): exactly comparable, no floating point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Scale(pub u32);

impl Scale {
    pub const ONE: Scale = Scale(1000);
    /// Bounds and step of the settings panel: from 0.5 to 3 by 0.25.
    pub const MIN: Scale = Scale(500);
    pub const MAX: Scale = Scale(3000);
    pub const STEP: u32 = 250;

    /// From the compositor's value (1.0, 1.25, 1.333333…).
    pub fn from_f64(v: f64) -> Option<Scale> {
        if !v.is_finite() || v <= 0.0 || v > 10.0 {
            return None;
        }
        let m = (v * 1000.0).round() as u32;
        (m > 0).then_some(Scale(m))
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / 1000.0
    }

    /// Displayed label: "1.0", "1.25", "1.2".
    pub fn label(self) -> String {
        let (whole, frac) = (self.0 / 1000, self.0 % 1000);
        if frac == 0 { format!("{whole}.0") } else { format!("{whole}.{frac:03}").trim_end_matches('0').to_string() }
    }

    /// Next step (`dir` > 0) or previous one, clamped to [0.5; 3]. A scale
    /// off the grid (1.2) first snaps to the grid (1.25 or 1.0).
    pub fn step(self, dir: i32) -> Scale {
        let s = self.0;
        let next = if dir > 0 {
            (s / Self::STEP + 1) * Self::STEP
        } else if s.is_multiple_of(Self::STEP) {
            s.saturating_sub(Self::STEP)
        } else {
            s / Self::STEP * Self::STEP
        };
        Scale(next.clamp(Self::MIN.0, Self::MAX.0))
    }
}
