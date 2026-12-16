//! The `night-light` reply's body. Text: `off`, or `auto` / `on-until HH:MM` / `off-until HH:MM`
//! then `in-use yes|no`.

use super::{Lines, word, yes_no};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightState {
    Auto,
    /// Held on until this minute of the day (below 1440).
    OnUntil(u16),
    OffUntil(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightBody {
    /// No `[auto] night_light`, or no gamma control on the compositor.
    Off,
    On {
        state: NightState,
        in_use: bool,
    },
}

pub fn encode(x: &NightBody) -> String {
    let NightBody::On { state, in_use } = x else { return "off\n".into() };
    let state = match state {
        NightState::Auto => "auto".to_string(),
        NightState::OnUntil(m) => format!("on-until {:02}:{:02}", m % 1440 / 60, m % 60),
        NightState::OffUntil(m) => format!("off-until {:02}:{:02}", m % 1440 / 60, m % 60),
    };
    format!("{state}\nin-use {}\n", word(*in_use, "yes", "no"))
}

pub fn decode(body: &str) -> Result<NightBody, String> {
    let mut lines = Lines::new(body)?;
    let first = lines.need("the first line")?;
    let state = match first.split_once(' ') {
        None if first == "off" => return lines.end().map(|()| NightBody::Off),
        None if first == "auto" => NightState::Auto,
        Some(("on-until", at)) => NightState::OnUntil(clock(at)?),
        Some(("off-until", at)) => NightState::OffUntil(clock(at)?),
        _ => return Err("unknown night light state".into()),
    };
    let in_use = lines.need("in-use")?.strip_prefix("in-use ").ok_or("in-use is missing")?;
    let in_use = yes_no(in_use)?;
    lines.end()?;
    Ok(NightBody::On { state, in_use })
}

/// `HH:MM`, 00:00 to 23:59, as minutes of the day.
fn clock(s: &str) -> Result<u16, String> {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' || ![0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) {
        return Err("expected HH:MM".into());
    }
    let (h, m) = (u16::from(b[0] - b'0') * 10 + u16::from(b[1] - b'0'), u16::from(b[3] - b'0') * 10 + u16::from(b[4] - b'0'));
    if h > 23 || m > 59 {
        return Err("time out of range".into());
    }
    Ok(h * 60 + m)
}

#[cfg(test)]
mod tests;
