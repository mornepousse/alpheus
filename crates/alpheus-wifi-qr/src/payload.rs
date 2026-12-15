//! The pure half of the program: what a profile's `nmcli` lines say, which networks may be shared,
//! and the `WIFI:` string a phone reads.
//!
//! nmcli's output, as read from its source (`nmcli -g <fields> connection show uuid <uuid>`): one
//! line per field, in the order asked, an empty line for an empty value; in terse mode a `:` or a
//! `\` in a value is escaped with `\` (`unescape_terse` undoes it); an enum or a flags value reads
//! `0 (none)`, the number first; the SSID is printed as stored. `-g UUID,TYPE connection show
//! --active` prints one `uuid:type` line per active connection, the colon of a value escaped.
//!
//! Never:
//! - derive `Debug` on what holds the network's name or the password;
//! - read a password for a network that was refused.
//!
//! See: docs/features/network.md.

use alpheus_card::secret::Secret;
use alpheus_common::backends::network::valid_uuid;

/// What the code says the network needs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyMgmt {
    None,
    Wep,
    Wpa,
}

/// Why no code is made; `message` is what the card says, word for word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotConnected,
    Enterprise,
    EnhancedOpen,
    NotStored,
    BadName,
    NoSecret,
    NoNmcli,
    /// The active connection or the profile could not be read (nmcli failed, or answered nonsense).
    NoState,
    /// A WEP passphrase: NetworkManager derives the key from it, the stored text is not the key.
    Unsupported,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Refusal::NotConnected => "Not connected to a Wi-Fi network",
            Refusal::Enterprise => "Enterprise networks cannot be shared by QR code",
            Refusal::EnhancedOpen => "Enhanced Open networks cannot be shared by QR code",
            Refusal::NotStored => "The password is not stored here: no QR code is possible",
            Refusal::BadName => "This network's name cannot be put in a QR code",
            Refusal::NoSecret => "Could not read the password",
            Refusal::NoNmcli => "Could not run nmcli",
            Refusal::NoState => "Could not read the Wi-Fi state",
            Refusal::Unsupported => "WEP passphrases cannot be shared by QR code",
        }
    }
}

/// The connected network's profile, without its password.
pub struct Profile {
    pub ssid: String,
    pub hidden: bool,
    pub kind: KeyMgmt,
    /// Which of a WEP network's four keys it transmits with (`wep-tx-keyidx`); 0 for the others.
    pub wep_key: u8,
}

/// The characters of a terse nmcli value: `\:` is `:`, `\\` is `\`, nothing else is an escape (nmcli
/// escapes those two only, `src/nmcli/utils.c` `print_data`), so a lone backslash stays.
pub fn unescaped(text: &str) -> impl Iterator<Item = char> + '_ {
    let mut chars = text.chars().peekable();
    std::iter::from_fn(move || {
        let c = chars.next()?;
        if c == '\\' && matches!(chars.peek(), Some(':' | '\\')) {
            return chars.next();
        }
        Some(c)
    })
}

/// `unescaped`, collected.
pub fn unescape_terse(line: &str) -> String {
    unescaped(line).collect()
}

/// The uuid of the first Wi-Fi line of `UUID,TYPE`, when it is one nmcli may be given.
pub fn active_wifi(stdout: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(stdout).ok()?;
    text.lines().find_map(|line| {
        let (uuid, kind) = line.split_once(':')?;
        (kind == "802-11-wireless" && valid_uuid(uuid)).then(|| uuid.to_string())
    })
}

/// The number a flags line starts with (`1 (agent-owned)`); `None` when it holds none.
fn flags(line: &str) -> Option<u32> {
    let digits: String = line.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Flag bits 1 (agent-owned) and 2 (not saved): NetworkManager does not hold the secret.
fn not_stored(line: &str) -> bool {
    flags(line).is_some_and(|f| f & 0b11 != 0)
}

/// The profile from the lines asked for: ssid, hidden, key-mgmt, psk-flags, wep-key-flags,
/// wep-tx-keyidx, wep-key-type. nmcli
/// prints a field only when its setting exists, so an open network gives the first two alone.
/// A network that cannot be shared is refused here, before anything secret is read.
pub fn profile(stdout: &[u8]) -> Result<Profile, Refusal> {
    let Ok(text) = std::str::from_utf8(stdout) else { return Err(Refusal::BadName) };
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.len() < 2 || (lines.len() == 2 && lines[1].is_empty()) {
        return Err(Refusal::NoState);
    }
    lines.resize(7, "");
    let kind = match lines[2].trim() {
        "" => KeyMgmt::None,
        "none" => KeyMgmt::Wep,
        "wpa-psk" | "sae" | "wpa-none" => KeyMgmt::Wpa,
        "owe" => return Err(Refusal::EnhancedOpen),
        _ => return Err(Refusal::Enterprise),
    };
    let ssid = unescape_terse(lines[0]);
    if ssid.is_empty() || ssid.chars().any(char::is_control) {
        return Err(Refusal::BadName);
    }
    let applies = match kind {
        KeyMgmt::None => None,
        KeyMgmt::Wep => Some(lines[4]),
        KeyMgmt::Wpa => Some(lines[3]),
    };
    if applies.is_some_and(not_stored) {
        return Err(Refusal::NotStored);
    }
    let idx = lines[5].trim();
    let wep_key = match idx.parse::<u8>() {
        _ if kind != KeyMgmt::Wep || idx.is_empty() => 0,
        Ok(k) if k <= 3 => k,
        _ => return Err(Refusal::NoState),
    };
    // wep-key-type 2 is a passphrase: the key is derived from it, so the stored text is no key.
    if kind == KeyMgmt::Wep && flags(lines[6]) == Some(2) {
        return Err(Refusal::Unsupported);
    }
    Ok(Profile { ssid, hidden: lines[1].trim() == "yes", kind, wep_key })
}

/// The field that holds the secret of `kind` (`wep_key`, the key a WEP network transmits with).
pub fn secret_field(kind: KeyMgmt, wep_key: u8) -> Option<&'static str> {
    match kind {
        KeyMgmt::None => None,
        KeyMgmt::Wep => Some(match wep_key {
            1 => "802-11-wireless-security.wep-key1",
            2 => "802-11-wireless-security.wep-key2",
            3 => "802-11-wireless-security.wep-key3",
            _ => "802-11-wireless-security.wep-key0",
        }),
        KeyMgmt::Wpa => Some("802-11-wireless-security.psk"),
    }
}

/// `text` into `out`, `\ " : ; ,` each preceded by a backslash; `false` when `out` is full.
fn push_escaped(out: &mut Secret, text: &str) -> bool {
    text.chars().all(|c| (!matches!(c, '\\' | '"' | ':' | ';' | ',') || out.push('\\')) && out.push(c))
}

/// `WIFI:S:<ssid>;[T:<type>;][P:<secret>;][H:true;];` in a new `Secret` (it carries the password).
pub fn payload(p: &Profile, secret: Option<&Secret>) -> Result<Box<Secret>, Refusal> {
    let password = match (p.kind, secret) {
        (KeyMgmt::None, _) => None,
        (_, Some(s)) if !s.is_empty() => Some(std::str::from_utf8(s.bytes()).map_err(|_| Refusal::NoSecret)?),
        _ => return Err(Refusal::NoSecret),
    };
    let kind = match p.kind {
        KeyMgmt::None => "nopass",
        KeyMgmt::Wep => "WEP",
        KeyMgmt::Wpa => "WPA",
    };
    let mut out = Secret::new();
    let mut ok = "WIFI:S:".chars().all(|c| out.push(c)) && push_escaped(&mut out, &p.ssid);
    ok = ok && format!(";T:{kind};").chars().all(|c| out.push(c));
    if let Some(password) = password {
        ok = ok && "P:".chars().all(|c| out.push(c)) && push_escaped(&mut out, password) && out.push(';');
    }
    if p.hidden {
        ok = ok && "H:true;".chars().all(|c| out.push(c));
    }
    ok = ok && out.push(';');
    if ok { Ok(out) } else { Err(Refusal::NoSecret) }
}

#[cfg(test)]
mod tests;
