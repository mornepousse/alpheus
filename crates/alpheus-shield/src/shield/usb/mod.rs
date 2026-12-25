//! USBGuard's `list-devices` text, read by alpheus itself.
//!
//! It lists the blocked devices a `[shield] blocked`
//! command prints.
//!
//! Never: start a thread or a command, read a file, write a log line, or panic; a device's name is
//!   hostile text.
//! See: docs/features/shield.md, docs/decisions.md ("The picker line starts with the checked vendor and
//!   product ids")

pub use alpheus_vocab::shield::usb_device::UsbDevice;
use line::parse_line;

mod line;

/// At most this many devices are kept.
pub const DEVICES_MAX: usize = 64;
/// A device name is cut to this many characters.
pub const NAME_CHARS: usize = 64;

/// The devices of one listing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    pub devices: Vec<UsbDevice>,
    /// A device past `DEVICES_MAX` was dropped.
    pub more: bool,
}

/// The blocked devices in `out`: lossy UTF-8 per line (invalid bytes become U+FFFD rather than an
/// error), only `<id>: block id <vid:pid> …` lines.
pub fn parse_blocked(out: &[u8]) -> Parsed {
    let mut parsed = Parsed::default();
    for raw in out.split(|b| *b == b'\n') {
        let line = String::from_utf8_lossy(raw);
        let Some(device) = parse_line(&line) else { continue };
        if parsed.devices.len() == DEVICES_MAX {
            parsed.more = true;
            break;
        }
        parsed.devices.push(device);
    }
    parsed
}

/// `allow` with its `{id}` element replaced by the decimal id; None when `allow` is empty. Only a
/// whole element equal to `{id}` is replaced: the id comes from a parsed line and goes into one
/// argument, never into a larger one (`{id}` is one whole element).
pub fn allow_argv(allow: &[String], id: u32) -> Option<Vec<String>> {
    if allow.is_empty() {
        return None;
    }
    Some(allow.iter().map(|element| if element == "{id}" { id.to_string() } else { element.clone() }).collect())
}

/// The picker's row: `<vid:pid>  ·  <name>`, no id. The checked `vid:pid` comes first, in a fixed
/// width: a name (hostile text, cut at 64 characters) can never pose as one by ending in
/// `(1234:5678)`, because the real one is always what the row starts with. See docs/decisions.md,
/// "The picker line starts with the checked vendor and product ids".
pub fn picker_line(device: &UsbDevice) -> String {
    format!("{}  ·  {}", device.vid_pid, device.name)
}
