//! A colour temperature as gamma tables: Tanner Helland's blackbody approximation, scaled so that
//! the day's 6500 K is exactly white. Pure. Never: a table whose entry 0 is not black.

/// The day's temperature: white, the identity ramp.
pub const DAY_KELVIN: u16 = 6500;

fn raw(kelvin: f64) -> [f64; 3] {
    let t = kelvin / 100.0;
    let red = if t <= 66.0 { 255.0 } else { 329.698_727_446 * (t - 60.0).powf(-0.133_204_759_2) };
    let green =
        if t <= 66.0 { 99.470_802_586_1 * t.ln() - 161.119_568_166_1 } else { 288.122_169_528_3 * (t - 60.0).powf(-0.075_514_849_2) };
    let blue = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    [red, green, blue].map(|c| c.clamp(0.0, 255.0))
}

/// The share of each channel (0.0 to 1.0) that `kelvin` lets through; 6500 gives exactly white.
pub fn whitepoint(kelvin: u16) -> [f64; 3] {
    let day = raw(f64::from(DAY_KELVIN));
    let c = raw(f64::from(kelvin));
    [0, 1, 2].map(|i| (c[i] / day[i]).min(1.0))
}

/// Entry `i` of a table of `size` entries for a channel that lets `channel` (0.0 to 1.0) through.
pub fn ramp_entry(i: u32, size: u32, channel: f64) -> u16 {
    let last = f64::from(size.saturating_sub(1).max(1));
    (f64::from(i) / last * 65535.0 * channel).round() as u16
}

/// The three tables (red, green, blue) of `size` entries each for a gamma control of that size.
pub fn fill_ramp(size: u32, kelvin: u16) -> Vec<u16> {
    let mut out = Vec::with_capacity(3 * size as usize);
    for channel in whitepoint(kelvin) {
        out.extend((0..size).map(|i| ramp_entry(i, size, channel)));
    }
    out
}
