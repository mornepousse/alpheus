//! The values of a field: the fixed words and the plain number, read and written.

/// `yes` or `no`.
pub fn yes_no(s: &str) -> Result<bool, String> {
    match s {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err("expected yes or no".into()),
    }
}

/// `on` or `off`.
pub fn on_off(s: &str) -> Result<bool, String> {
    match s {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("expected on or off".into()),
    }
}

/// A plain decimal number: digits only, at most `max`.
pub fn number(s: &str, max: u32) -> Result<u32, String> {
    if s.is_empty() || s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err("expected a number".into());
    }
    s.parse::<u32>().ok().filter(|n| *n <= max).ok_or_else(|| "number out of range".to_string())
}

pub fn word(b: bool, yes: &'static str, no: &'static str) -> &'static str {
    if b { yes } else { no }
}
