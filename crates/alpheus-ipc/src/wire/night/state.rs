//! `NightState`, how the night light is held: by the clock, or on or off until a minute.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightState {
    Auto,
    /// Held on until this minute of the day (below 1440).
    OnUntil(u16),
    OffUntil(u16),
}
