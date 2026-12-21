//! The night light's group on the Automations page: one key (`auto.night_light`, saved as one
//! value) shown as a row that opens on its fields, by mode. `off` has the mode alone, `hours` adds
//! From, To and Temperature, `sun` adds Latitude, Longitude and Temperature. The arrows step a
//! field (the mode cycles, a time moves a quarter of an hour, the temperature a hundred kelvin, a
//! place a degree), Enter opens the text box on a field for an exact value.
//!
//! Never:
//! - save a field alone: every change sends the whole value, `from` and `to` together or the place
//!   together, since the two ways of saying where the night is exclude each other;
//! - check a range: the daemon's checks of `bar.toml` say 1000 to 6499, `-90 to 90` and `HH:MM`.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::lists::Entry;

/// One field of the group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Mode,
    From,
    To,
    Latitude,
    Longitude,
    Temperature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Off,
    Hours,
    Sun,
}

/// What the key's value says, in the file's own defaults where it says nothing.
#[derive(Debug, Clone, PartialEq)]
struct Night {
    mode: Mode,
    from: String,
    to: String,
    latitude: f64,
    longitude: f64,
    temperature: u16,
}

const DEFAULT_FROM: &str = "21:00";
const DEFAULT_TO: &str = "07:00";
const DEFAULT_TEMPERATURE: u16 = 4000;
/// The coolest and the warmest night the file takes (the daemon says so in its own words).
const KELVIN: (u16, u16) = (1000, 6499);
/// A step of a time, in minutes.
const QUARTER: i32 = 15;

/// A value of the key (`false`, or `{ from = "22:00", temperature = 4000, to = "06:30" }`).
fn parse(raw: &str) -> Night {
    let mut n = Night {
        mode: Mode::Off,
        from: DEFAULT_FROM.into(),
        to: DEFAULT_TO.into(),
        latitude: 0.0,
        longitude: 0.0,
        temperature: DEFAULT_TEMPERATURE,
    };
    let Some(inner) = raw.trim().strip_prefix('{').and_then(|r| r.strip_suffix('}')) else { return n };
    n.mode = Mode::Hours;
    for pair in inner.split(',') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let v = v.trim();
        let text = v.trim_matches('"').to_string();
        match k.trim() {
            "from" => n.from = text,
            "to" => n.to = text,
            "latitude" => (n.latitude, n.mode) = (text.parse().unwrap_or(0.0), Mode::Sun),
            "longitude" => (n.longitude, n.mode) = (text.parse().unwrap_or(0.0), Mode::Sun),
            "temperature" => n.temperature = text.parse().unwrap_or(DEFAULT_TEMPERATURE),
            _ => {}
        }
    }
    n
}

/// The one-line TOML of `n`: `false` when off, else the table, the keys of the other mode left out.
fn value(n: &Night) -> String {
    match n.mode {
        Mode::Off => "false".into(),
        Mode::Hours => format!("{{ from = \"{}\", temperature = {}, to = \"{}\" }}", n.from, n.temperature, n.to),
        Mode::Sun => format!("{{ latitude = {:.2}, longitude = {:.2}, temperature = {} }}", n.latitude, n.longitude, n.temperature),
    }
}

/// What the row says: `off`, `22:00 → 06:30 · 4000 K` or `sun 48.90, 2.30 · 3500 K`.
pub fn summary(raw: &str) -> String {
    let n = parse(raw);
    match n.mode {
        Mode::Off => "off".into(),
        Mode::Hours => format!("{} → {} · {} K", n.from, n.to, n.temperature),
        Mode::Sun => format!("sun {:.2}, {:.2} · {} K", n.latitude, n.longitude, n.temperature),
    }
}

/// The fields the group shows for this value, in order.
pub fn fields(raw: &str) -> Vec<Field> {
    match parse(raw).mode {
        Mode::Off => vec![Field::Mode],
        Mode::Hours => vec![Field::Mode, Field::From, Field::To, Field::Temperature],
        Mode::Sun => vec![Field::Mode, Field::Latitude, Field::Longitude, Field::Temperature],
    }
}

/// The group's rows: a label and the field's value.
pub fn entries(raw: &str) -> Vec<Entry> {
    let n = parse(raw);
    fields(raw)
        .into_iter()
        .map(|f| {
            let (label, shown) = match f {
                Field::Mode => ("Mode", mode_word(n.mode).to_string()),
                Field::From => ("From", n.from.clone()),
                Field::To => ("To", n.to.clone()),
                Field::Latitude => ("Latitude", format!("{:.2}", n.latitude)),
                Field::Longitude => ("Longitude", format!("{:.2}", n.longitude)),
                Field::Temperature => ("Temperature", format!("{} K", n.temperature)),
            };
            Entry { text: format!("{label:<13}{shown}"), on: true, divider: false }
        })
        .collect()
}

fn mode_word(m: Mode) -> &'static str {
    match m {
        Mode::Off => "off",
        Mode::Hours => "hours",
        Mode::Sun => "sun",
    }
}

/// The value after the mode moved one place along off, hours, sun (and round); the temperature goes along.
pub fn next_mode(raw: &str, dir: i8) -> Option<String> {
    let mut n = parse(raw);
    n.mode = match (n.mode, dir.signum()) {
        (Mode::Off, 1) | (Mode::Sun, -1) => Mode::Hours,
        (Mode::Hours, 1) | (Mode::Off, -1) => Mode::Sun,
        (Mode::Sun, 1) | (Mode::Hours, -1) => Mode::Off,
        _ => return None,
    };
    Some(value(&n))
}

/// The value after the arrows moved the `at`th field of the group one step in `dir`; None at an end.
pub fn adjust(raw: &str, at: usize, dir: i8) -> Option<String> {
    let field = *fields(raw).get(at)?;
    let mut n = parse(raw);
    let d = i32::from(dir.signum());
    match field {
        Field::Mode => return next_mode(raw, dir),
        Field::From => n.from = moved_time(&n.from, d)?,
        Field::To => n.to = moved_time(&n.to, d)?,
        Field::Latitude => n.latitude = (n.latitude + f64::from(d)).clamp(-90.0, 90.0),
        Field::Longitude => n.longitude = (n.longitude + f64::from(d)).clamp(-180.0, 180.0),
        Field::Temperature => {
            let t = (i32::from(n.temperature) + d * 100).clamp(i32::from(KELVIN.0), i32::from(KELVIN.1)) as u16;
            if t == n.temperature {
                return None;
            }
            n.temperature = t;
        }
    }
    Some(value(&n))
}

/// `HH:MM` a quarter of an hour on, round the clock; None when it is not a time to step from.
fn moved_time(text: &str, d: i32) -> Option<String> {
    let (h, m) = text.split_once(':')?;
    let minutes = (h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()? + d * QUARTER).rem_euclid(24 * 60);
    Some(format!("{:02}:{:02}", minutes / 60, minutes % 60))
}

/// What the text box opens on for `field`.
pub fn text_of(raw: &str, field: Field) -> String {
    let n = parse(raw);
    match field {
        Field::Mode => mode_word(n.mode).to_string(),
        Field::From => n.from,
        Field::To => n.to,
        Field::Latitude => format!("{:.2}", n.latitude),
        Field::Longitude => format!("{:.2}", n.longitude),
        Field::Temperature => n.temperature.to_string(),
    }
}

/// The value with `field` set to what was typed. A time is sent as typed (the daemon checks `HH:MM`
/// and says so); a number that is not one is refused here, there is no value to send.
pub fn edited(raw: &str, field: Field, text: &str) -> Result<String, String> {
    let mut n = parse(raw);
    let text = text.trim();
    match field {
        Field::Mode => return Err("use the arrows".into()),
        Field::From => n.from = text.into(),
        Field::To => n.to = text.into(),
        Field::Latitude => n.latitude = text.parse().map_err(|_| "a number")?,
        Field::Longitude => n.longitude = text.parse().map_err(|_| "a number")?,
        Field::Temperature => n.temperature = text.parse().map_err(|_| "a whole number of kelvin")?,
    }
    Ok(value(&n))
}

#[cfg(test)]
mod tests;
