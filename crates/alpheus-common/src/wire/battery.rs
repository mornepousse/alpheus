//! The `battery` reply's body. Text: `off`, or `limitable` then `limit <start> <end>` (or
//! `limit none`), `one-shot on|off`, `can-one-shot yes|no`, `health <percent> [<cycles>]` (absent
//! when unknown) and `on-mains yes|no|unknown`.

use super::{Fields, Lines, number, on_off, word, yes_no};

/// What the daemon last read of a battery that can take a charge limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryInfo {
    /// The charge thresholds (start, end) in percent; None when none is set.
    pub limit: Option<(u8, u8)>,
    /// The one-shot full charge is on.
    pub one_shot: bool,
    /// The laptop can take the one-shot now (on mains, a limit set).
    pub can_one_shot: bool,
    /// The battery's health in percent, with its charge cycles when known.
    pub health: Option<u8>,
    pub cycles: Option<u32>,
    pub on_mains: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryBody {
    /// The battery module is off, or UPower cannot limit.
    Off,
    On(BatteryInfo),
}

const KEYS: [&str; 5] = ["limit", "one-shot", "can-one-shot", "health", "on-mains"];

pub fn encode(x: &BatteryBody) -> String {
    let BatteryBody::On(b) = x else { return "off\n".into() };
    let mut out = String::from("limitable\n");
    match b.limit {
        Some((s, e)) => out.push_str(&format!("limit {s} {e}\n")),
        None => out.push_str("limit none\n"),
    }
    out.push_str(&format!("one-shot {}\ncan-one-shot {}\n", word(b.one_shot, "on", "off"), word(b.can_one_shot, "yes", "no")));
    match (b.health, b.cycles) {
        (Some(h), Some(c)) => out.push_str(&format!("health {h} {c}\n")),
        (Some(h), None) => out.push_str(&format!("health {h}\n")),
        _ => {}
    }
    let mains = match b.on_mains {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    out.push_str(&format!("on-mains {mains}\n"));
    out
}

pub fn decode(body: &str) -> Result<BatteryBody, String> {
    let mut lines = Lines::new(body)?;
    match lines.need("the first line")? {
        "off" => lines.end().map(|()| BatteryBody::Off),
        "limitable" => decode_on(lines),
        _ => Err("unknown battery state".into()),
    }
}

fn decode_on(lines: Lines<'_>) -> Result<BatteryBody, String> {
    let mut fields = Fields::new(lines, &KEYS);
    let mut b = BatteryInfo { limit: None, one_shot: false, can_one_shot: false, health: None, cycles: None, on_mains: None };
    let mut mains = false;
    while let Some((at, v)) = fields.field()? {
        match at {
            0 => b.limit = limit(v)?,
            1 => b.one_shot = on_off(v)?,
            2 => b.can_one_shot = yes_no(v)?,
            3 => (b.health, b.cycles) = health(v)?,
            _ => {
                mains = true;
                b.on_mains = match v {
                    "unknown" => None,
                    other => Some(yes_no(other)?),
                };
            }
        }
    }
    if !(fields.has(0) && fields.has(1) && fields.has(2) && mains) {
        return Err("a battery field is missing".into());
    }
    Ok(BatteryBody::On(b))
}

fn limit(v: &str) -> Result<Option<(u8, u8)>, String> {
    if v == "none" {
        return Ok(None);
    }
    let (s, e) = v.split_once(' ').ok_or("limit needs two numbers")?;
    let (s, e) = (number(s, 100)?, number(e, 100)?);
    if s > e {
        return Err("limit start past its end".into());
    }
    Ok(Some((s as u8, e as u8)))
}

fn health(v: &str) -> Result<(Option<u8>, Option<u32>), String> {
    let (p, cycles) = match v.split_once(' ') {
        Some((p, c)) => (p, Some(number(c, u32::MAX)?)),
        None => (v, None),
    };
    Ok((Some(number(p, 100)? as u8), cycles))
}

#[cfg(test)]
mod tests;
