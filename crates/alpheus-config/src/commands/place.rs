//! `Place`, where the machine is for the automatic rules.

/// When the night is: by the sun at a place, or by the clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Sun {
        latitude: f64,
        longitude: f64,
    },
    /// Minutes of the local day.
    Hours {
        from: u16,
        to: u16,
    },
}
