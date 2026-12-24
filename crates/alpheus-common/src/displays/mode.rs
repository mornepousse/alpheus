//! `Mode`, a display mode, its refresh rate rounded to the hertz.

use std::fmt;

/// Display mode, refresh rate rounded to the hertz: "1920x1080@60".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
}

impl Mode {
    /// "1920x1080@60"; `None` if unreadable or of zero size (a disabled
    /// output can report "0x0@0"). A refresh of 0 is one the compositor does
    /// not know (the protocol's 0 mHz: headless and virtual outputs).
    pub fn parse(s: &str) -> Option<Mode> {
        let (size, hz) = s.trim().split_once('@')?;
        let (w, h) = size.split_once('x')?;
        let m = Mode { width: w.parse().ok()?, height: h.parse().ok()?, refresh: hz.parse().ok()? };
        (m.width > 0 && m.height > 0).then_some(m)
    }

    /// Displayed label: "1920×1080@60"; "1280×720" for a refresh the
    /// compositor does not know.
    pub fn label(&self) -> String {
        if self.refresh == 0 {
            format!("{}×{}", self.width, self.height)
        } else {
            format!("{}×{}@{}", self.width, self.height, self.refresh)
        }
    }
}

/// The wire's and the profiles' shape: "1920x1080@60".
impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}@{}", self.width, self.height, self.refresh)
    }
}
