//! The `shield-devices` reply's body. Text: `off`, `unknown`, `unlisted`, or `listed <n>` then `n`
//! lines `<id>\t<vid:pid>\t<name>`.

use super::{Lines, number};

/// The most devices a body lists.
pub const DEVICES_SHOWN: usize = 32;
/// The longest device name, in characters.
pub const MAX_NAME_CHARS: usize = 64;
/// What the daemon answers a Shield verb when `bar.toml` has no `[shield]`: the control center
/// hides its Shield section on this text, so the two sides spell it from here.
pub const NOT_CONFIGURED: &str = "shield is not configured in bar.toml";

/// A device Shield blocks, as USBGuard numbers it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedDevice {
    pub id: u32,
    /// `1234:abcd`: four lowercase hex digits, a colon, four more.
    pub vid_pid: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShieldBody {
    /// `[shield]` is off.
    Off,
    /// The state could not be read.
    Unknown,
    /// Shield is on and the blocked devices are these (at most `DEVICES_SHOWN`).
    Listed(Vec<BlockedDevice>),
    /// Shield is on, the devices could not be listed.
    Unlisted,
}

/// Writes what `decode` accepts: a device whose `vid:pid` is not well formed is left out, a name
/// is cleaned (a control character becomes a space) and cut, and the list is capped.
pub fn encode(x: &ShieldBody) -> String {
    match x {
        ShieldBody::Off => "off\n".into(),
        ShieldBody::Unknown => "unknown\n".into(),
        ShieldBody::Unlisted => "unlisted\n".into(),
        ShieldBody::Listed(devices) => {
            let shown: Vec<&BlockedDevice> = devices.iter().filter(|d| vid_pid_ok(&d.vid_pid)).take(DEVICES_SHOWN).collect();
            let mut out = format!("listed {}\n", shown.len());
            for d in shown {
                let name: String = d.name.chars().take(MAX_NAME_CHARS).map(|c| if c.is_control() { ' ' } else { c }).collect();
                out.push_str(&format!("{}\t{}\t{name}\n", d.id, d.vid_pid));
            }
            out
        }
    }
}

pub fn decode(body: &str) -> Result<ShieldBody, String> {
    let mut lines = Lines::new(body)?;
    let first = lines.need("the first line")?;
    let simple = match first {
        "off" => Some(ShieldBody::Off),
        "unknown" => Some(ShieldBody::Unknown),
        "unlisted" => Some(ShieldBody::Unlisted),
        _ => None,
    };
    if let Some(simple) = simple {
        return lines.end().map(|()| simple);
    }
    let n = number(first.strip_prefix("listed ").ok_or("unknown Shield state")?, DEVICES_SHOWN as u32)? as usize;
    let mut devices = Vec::with_capacity(n);
    for _ in 0..n {
        devices.push(device(lines.need("a device")?)?);
    }
    lines.end()?;
    Ok(ShieldBody::Listed(devices))
}

fn device(line: &str) -> Result<BlockedDevice, String> {
    let mut parts = line.split('\t');
    let (Some(id), Some(vid_pid), Some(name), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err("a device needs three fields".into());
    };
    if !vid_pid_ok(vid_pid) {
        return Err("bad vendor and product id".into());
    }
    if name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
        return Err("bad device name".into());
    }
    Ok(BlockedDevice { id: number(id, u32::MAX)?, vid_pid: vid_pid.into(), name: name.into() })
}

fn vid_pid_ok(s: &str) -> bool {
    let hex = |h: &str| h.len() == 4 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    s.split_once(':').is_some_and(|(v, p)| hex(v) && hex(p))
}

#[cfg(test)]
mod tests;
