//! Voice: read aloud and dictation (`docs/configuration.md`). Both halves are switched on by the
//! presence of their engine's argv in `[voice]` and cost nothing while it is absent.

mod config;
mod split;

pub use config::VoiceConfig;
use serde::{Deserialize, Deserializer};

/// A speed in hundredths (`150` is ×1.5), 50 to 300 once checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed(pub u16);

impl Speed {
    /// One step of ±0.25, clamped to 0.5..=3.0.
    pub fn step(self, faster: bool) -> Speed {
        let n = if faster { self.0.saturating_add(25) } else { self.0.saturating_sub(25) };
        Speed(n.clamp(50, 300))
    }

    /// The decimal written for `{speed}`: `1.5`, `1.25`, `1.0`.
    pub fn text(self) -> String {
        let (whole, hundredths) = (self.0 / 100, self.0 % 100);
        match hundredths {
            0 => format!("{whole}.0"),
            h if h % 10 == 0 => format!("{whole}.{}", h / 10),
            h => format!("{whole}.{h:02}"),
        }
    }
}

/// Read as a float; bounds are `VoiceConfig::checked`'s, so a wrong value names its key.
impl<'de> Deserialize<'de> for Speed {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Speed, D::Error> {
        let f = f64::deserialize(d)?;
        Ok(Speed((f * 100.0).round().clamp(0.0, f64::from(u16::MAX)) as u16))
    }
}

/// Where `{speed}` is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedAt {
    Engine,
    Player,
    Nowhere,
}
