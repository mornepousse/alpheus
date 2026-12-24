//! The scan for address shapes: where one may start, and which look-alikes it leaves alone.

use super::addresses::{bare_mac, cisco_mac, hex_id, ipv4, ipv6, mac, uuid};
use super::exact::escaped_before;

/// Replaces every MAC, UUID, IPv6, IPv4 and e-mail shape. The scan tries each shape at every
/// position that follows a boundary (a character that is not part of a word), so an address
/// glued to a label by punctuation (`BSSID:aa:…`, `wlan0-aa:…`, `dev_AA_…`) is found. A dotted
/// quad right after the word "version" is a version, not an address; any other is redacted.
pub(super) fn replace_shapes(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if (c.is_ascii_hexdigit() || c == ':') && boundary_before(&chars, i) {
            let hit = uuid(&chars[i..])
                .map(|n| (n, "<uuid>"))
                .or_else(|| hex_id(&chars[i..]).map(|n| (n, "<id>")))
                .or_else(|| mac(&chars[i..]).map(|n| (n, "<mac>")))
                .or_else(|| cisco_mac(&chars[i..]).map(|n| (n, "<mac>")))
                .or_else(|| bare_mac(&chars[i..]).map(|n| (n, "<mac>")))
                .or_else(|| ipv6(&chars[i..]).map(|n| (n, "<ip>")))
                .or_else(|| {
                    (!inside_dotted_number(&chars, i) && !after_port_digit(&chars, i))
                        .then(|| ipv4(&chars[i..]).filter(|&n| !version_token(&chars, i, n)).map(|n| (n, "<ip>")))
                        .flatten()
                });
            if let Some((n, to)) = hit {
                out.push_str(to);
                i += n;
                continue;
            }
        }
        // `0xaabbccddeeff`: a bare 12-hex right after a hex prefix.
        if c.is_ascii_hexdigit()
            && after_hex_prefix(&chars, i)
            && let Some(n) = bare_mac(&chars[i..])
        {
            out.push_str("<mac>");
            i += n;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Not in the middle of a word. A systemd `\x2d` escape (a dash in a unit name) counts as a
/// boundary: the text after it starts a new token.
fn boundary_before(chars: &[char], i: usize) -> bool {
    let Some(&prev) = i.checked_sub(1).map(|p| &chars[p]) else { return true };
    if !prev.is_alphanumeric() {
        return true;
    }
    escaped_before(chars, i)
}

/// `0x` right before `i`, itself at a word start.
fn after_hex_prefix(chars: &[char], i: usize) -> bool {
    i >= 2 && chars[i - 2] == '0' && chars[i - 1].eq_ignore_ascii_case(&'x') && (i == 2 || !chars[i - 3].is_alphanumeric())
}

/// A dot right after a digit: the tail of a longer dotted number (`1.2.3.4.5`), not an address
/// of its own. Only a dotted quad is held to it, never a MAC or a UUID.
fn inside_dotted_number(chars: &[char], i: usize) -> bool {
    i >= 2 && chars[i - 1] == '.' && chars[i - 2].is_ascii_digit()
}

/// A digit and a dash right before `i`: the tail of a USB port path (`usb 2-1.2.1.3:`, `hub
/// 2-1.2.1.3:1.0`), not an address. Only when the token that holds the dash follows `usb` or
/// `hub`: `range 10.0.0.1-10.0.0.9` is two addresses.
fn after_port_digit(chars: &[char], i: usize) -> bool {
    if !(i >= 2 && chars[i - 1] == '-' && chars[i - 2].is_ascii_digit()) {
        return false;
    }
    let start = (0..i).rev().find(|&k| !(chars[k].is_ascii_digit() || matches!(chars[k], '.' | '-'))).map_or(0, |k| k + 1);
    previous_word(chars, start).is_some_and(|w| w.eq_ignore_ascii_case("usb") || w.eq_ignore_ascii_case("hub"))
}

/// The alphabetic word right before `end` (after one space).
fn previous_word(chars: &[char], end: usize) -> Option<String> {
    let end = end.checked_sub(1).filter(|&e| chars[e] == ' ')?;
    let start = (0..end).rev().find(|&k| !chars[k].is_alphabetic()).map_or(0, |k| k + 1);
    Some(chars[start..end].iter().collect())
}

/// The dotted quad at `i` (`n` characters) is a version, not an address: right after `version`,
/// or after `firmware` or `kernel` when a suffix follows it (`6.1.2.3-rc1`, `5.15.153.1-generic`:
/// a real release string); a bare quad after those two words is an address.
fn version_token(chars: &[char], i: usize, n: usize) -> bool {
    let Some(word) = previous_word(chars, i) else { return false };
    if word.eq_ignore_ascii_case("version") {
        return true;
    }
    (word.eq_ignore_ascii_case("firmware") || word.eq_ignore_ascii_case("kernel"))
        && chars.get(i + n).is_some_and(|c| matches!(c, '-' | '+' | '_') || c.is_alphabetic())
}
