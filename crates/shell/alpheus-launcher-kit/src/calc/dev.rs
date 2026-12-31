//! Developer conversions handled by the calculator: colours (`#rgb`, `#rrggbb`, `rgb()`, `hsl()`),
//! Unix file modes (`chmod 755`, `chmod rwxr-xr-x`), and IPv4 CIDR subnets (`192.168.1.0/24`).
//! Pure, bounded, no I/O.

use super::answer::Answer;
use super::evaluate::MAX_INPUT;
use std::net::Ipv4Addr;

/// Tries a developer conversion on a trimmed input; `None` lets the arithmetic evaluator run.
pub(crate) fn evaluate(input: &str) -> Option<Answer> {
    if input.is_empty() || input.chars().count() > MAX_INPUT {
        return None;
    }
    colour(input).or_else(|| chmod(input)).or_else(|| cidr(input))
}

/// `#rgb`, `#rrggbb`, `rgb(r, g, b)` or `hsl(h, s%, l%)`.
fn colour(input: &str) -> Option<Answer> {
    if let Some(hex) = input.strip_prefix('#') {
        return hex_colour(hex);
    }
    if let Some(inner) = strip_call(input, "rgb") {
        let [r, g, b] = parse_rgb_args(inner)?;
        let (h, s, l) = rgb_to_hsl(r, g, b);
        let packed = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
        return Some(Answer {
            text: format!("#{r:02x}{g:02x}{b:02x}"),
            bases: Some((format!("hsl({h}, {s}%, {l}%)"), format!("0x{packed:06x}"))),
        });
    }
    if let Some(inner) = strip_call(input, "hsl") {
        let (h, s, l) = parse_hsl_args(inner)?;
        let (r, g, b) = hsl_to_rgb(h, s, l);
        let packed = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
        return Some(Answer {
            text: format!("#{r:02x}{g:02x}{b:02x}"),
            bases: Some((format!("rgb({r}, {g}, {b})"), format!("0x{packed:06x}"))),
        });
    }
    None
}

fn hex_colour(hex: &str) -> Option<Answer> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let (r, g, b, short) = match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            (r, g, b, true)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (r, g, b, false)
        }
        _ => return None,
    };
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let packed = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
    let second = if short { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("0x{packed:06x}") };
    Some(Answer { text: format!("rgb({r}, {g}, {b})"), bases: Some((format!("hsl({h}, {s}%, {l}%)"), second)) })
}

/// Case-insensitive `<name>(<inner>)`, trimming around the parentheses.
fn strip_call<'a>(input: &'a str, name: &str) -> Option<&'a str> {
    let head = input.get(..name.len())?;
    if !head.eq_ignore_ascii_case(name) {
        return None;
    }
    let rest = input[name.len()..].trim_start();
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    Some(inner)
}

fn parse_rgb_args(inner: &str) -> Option<[u8; 3]> {
    let mut parts = inner.split(',');
    let r = parts.next()?.trim().parse::<u8>().ok()?;
    let g = parts.next()?.trim().parse::<u8>().ok()?;
    let b = parts.next()?.trim().parse::<u8>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([r, g, b])
}

fn parse_hsl_args(inner: &str) -> Option<(u16, u8, u8)> {
    let mut parts = inner.split(',');
    let h_raw = parts.next()?.trim();
    let h = h_raw.strip_suffix("deg").unwrap_or(h_raw).trim().parse::<u16>().ok()?;
    let s_raw = parts.next()?.trim();
    let l_raw = parts.next()?.trim();
    if parts.next().is_some() || h > 360 {
        return None;
    }
    let s = s_raw.strip_suffix('%').unwrap_or(s_raw).trim().parse::<u8>().ok()?;
    let l = l_raw.strip_suffix('%').unwrap_or(l_raw).trim().parse::<u8>().ok()?;
    if s > 100 || l > 100 {
        return None;
    }
    Some((h % 360, s, l))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let max_u = r.max(g).max(b);
    let min_u = r.min(g).min(b);
    let rf = f64::from(r) / 255.0;
    let gf = f64::from(g) / 255.0;
    let bf = f64::from(b) / 255.0;
    let max = f64::from(max_u) / 255.0;
    let min = f64::from(min_u) / 255.0;
    let l = max.midpoint(min);
    if max_u == min_u {
        return (0, 0, pct_u8(l));
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h_raw = if max_u == r {
        (gf - bf) / d + if g < b { 6.0 } else { 0.0 }
    } else if max_u == g {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    let h = ((h_raw * 60.0).round() as i32).rem_euclid(360) as u16;
    (h, pct_u8(s), pct_u8(l))
}

fn hsl_to_rgb(h: u16, s: u8, l: u8) -> (u8, u8, u8) {
    let h = h % 360;
    let sf = f64::from(s) / 100.0;
    let lf = f64::from(l) / 100.0;
    let c = (1.0 - (2.0 * lf - 1.0).abs()) * sf;
    let x = c * (1.0 - ((f64::from(h) / 60.0) % 2.0 - 1.0).abs());
    let m = lf - c * 0.5;
    let (r1, g1, b1) = match h / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (chan_u8(r1 + m), chan_u8(g1 + m), chan_u8(b1 + m))
}

fn pct_u8(v: f64) -> u8 {
    (v * 100.0).round().clamp(0.0, 100.0) as u8
}

fn chan_u8(v: f64) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// `chmod <octal>` (3 or 4 octal digits) or `chmod <symbolic>` (9 permission chars, or 10 with
/// an `ls -l` file-type prefix).
fn chmod(input: &str) -> Option<Answer> {
    let head = input.get(..5)?;
    if !head.eq_ignore_ascii_case("chmod") {
        return None;
    }
    let after = &input[5..];
    if !after.starts_with(char::is_whitespace) {
        return None;
    }
    let arg = after.trim();
    if arg.is_empty() || arg.contains(char::is_whitespace) {
        return None;
    }
    if matches!(arg.len(), 3 | 4) && arg.bytes().all(|b| matches!(b, b'0'..=b'7')) {
        let mode = u16::from_str_radix(arg, 8).ok()?;
        let sym = format_chmod(mode);
        return Some(Answer { text: sym, bases: Some((format!("{mode:04o}"), format!("{mode:#b}"))) });
    }
    let mode = parse_symbolic_chmod(arg)?;
    Some(Answer { text: format!("{mode:04o}"), bases: Some((format!("{mode:#x}"), format!("{mode:#b}"))) })
}

fn format_chmod(mode: u16) -> String {
    let bit = |mask: u16, ch: char| if mode & mask != 0 { ch } else { '-' };
    let exec = |x_mask: u16, s_mask: u16, lower: char, upper: char| match (mode & x_mask != 0, mode & s_mask != 0) {
        (true, true) => lower,
        (false, true) => upper,
        (true, false) => 'x',
        (false, false) => '-',
    };
    let mut s = String::with_capacity(9);
    s.push(bit(0o400, 'r'));
    s.push(bit(0o200, 'w'));
    s.push(exec(0o100, 0o4000, 's', 'S'));
    s.push(bit(0o040, 'r'));
    s.push(bit(0o020, 'w'));
    s.push(exec(0o010, 0o2000, 's', 'S'));
    s.push(bit(0o004, 'r'));
    s.push(bit(0o002, 'w'));
    s.push(exec(0o001, 0o1000, 't', 'T'));
    s
}

fn parse_symbolic_chmod(arg: &str) -> Option<u16> {
    let bytes = arg.as_bytes();
    let perms = match bytes.len() {
        9 => bytes,
        10 if matches!(bytes[0], b'-' | b'd' | b'l' | b'c' | b'b' | b'p' | b's') => &bytes[1..],
        _ => return None,
    };
    let mut mode: u16 = 0;
    mode |= match perms[0] {
        b'r' => 0o400,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[1] {
        b'w' => 0o200,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[2] {
        b'x' => 0o100,
        b's' => 0o4100,
        b'S' => 0o4000,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[3] {
        b'r' => 0o040,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[4] {
        b'w' => 0o020,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[5] {
        b'x' => 0o010,
        b's' => 0o2010,
        b'S' => 0o2000,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[6] {
        b'r' => 0o004,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[7] {
        b'w' => 0o002,
        b'-' => 0,
        _ => return None,
    };
    mode |= match perms[8] {
        b'x' => 0o001,
        b't' => 0o1001,
        b'T' => 0o1000,
        b'-' => 0,
        _ => return None,
    };
    Some(mode)
}

/// IPv4 CIDR subnet (`a.b.c.d/p`, `p` in `0..=32`): usable host range, host count and netmask.
fn cidr(input: &str) -> Option<Answer> {
    let (ip_str, prefix_str) = input.split_once('/')?;
    if ip_str.contains(char::is_whitespace) || prefix_str.is_empty() || !prefix_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let addr: Ipv4Addr = ip_str.parse().ok()?;
    let prefix: u32 = prefix_str.parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask = if prefix == 0 { 0 } else { !0u32 << (32 - prefix) };
    let net = u32::from(addr) & mask;
    let bcast = net | !mask;
    let mask_ip = Ipv4Addr::from(mask);
    match prefix {
        32 => Some(Answer { text: Ipv4Addr::from(net).to_string(), bases: Some(("1 host".into(), mask_ip.to_string())) }),
        31 => Some(Answer {
            text: format!("{} - {}", Ipv4Addr::from(net), Ipv4Addr::from(bcast)),
            bases: Some(("2 hosts".into(), mask_ip.to_string())),
        }),
        _ => {
            let first = Ipv4Addr::from(net + 1);
            let last = Ipv4Addr::from(bcast - 1);
            let hosts = (1u64 << (32 - prefix)) - 2;
            Some(Answer { text: format!("{first} - {last}"), bases: Some((format!("{hosts} hosts"), mask_ip.to_string())) })
        }
    }
}
