//! The address shapes themselves: boot ids, MACs, UUIDs, IPv4 and IPv6, each as a length from a position.

/// The next character is not part of the same word.
fn boundary_after(chars: &[char], n: usize) -> bool {
    chars.get(n).is_none_or(|c| !c.is_alphanumeric())
}

/// Thirty-two hex digits as a token of their own: a boot, invocation or machine id. Returns the
/// length.
pub(super) fn hex_id(s: &[char]) -> Option<usize> {
    (hex_run(s, 32) && boundary_after(s, 32)).then_some(32)
}

fn hex_run(s: &[char], n: usize) -> bool {
    s.len() >= n && s[..n].iter().all(char::is_ascii_hexdigit)
}

/// Six pairs of hex digits joined by one of `:`, `-` or `_`. Returns the length.
pub(super) fn mac(s: &[char]) -> Option<usize> {
    // An optional `0x` prefix.
    let off = if s.first() == Some(&'0') && s.get(1).is_some_and(|c| c.eq_ignore_ascii_case(&'x')) { 2 } else { 0 };
    let t = &s[off..];
    let sep = *t.get(2)?;
    if !matches!(sep, ':' | '-' | '_') {
        return None;
    }
    for g in 0..6 {
        if !hex_run(&t[g * 3..], 2) || (g < 5 && t.get(g * 3 + 2) != Some(&sep)) {
            return None;
        }
    }
    // A longer chain of pairs (an EUI-64, a stray byte) goes with it, whole.
    let mut n = 17;
    while t.get(n) == Some(&sep) && hex_run(t.get(n + 1..)?, 2) {
        n += 3;
    }
    boundary_after(t, n).then_some(off + n)
}

/// Cisco's `aabb.ccdd.eeff`. Returns the length.
pub(super) fn cisco_mac(s: &[char]) -> Option<usize> {
    for g in 0..3 {
        if !hex_run(s.get(g * 5..)?, 4) || (g < 2 && s.get(g * 5 + 4) != Some(&'.')) {
            return None;
        }
    }
    boundary_after(s, 14).then_some(14)
}

/// Twelve hex digits as a token of their own (`AABBCCDDEEFF`), not all decimal (a plain number
/// is not one). Returns the length.
pub(super) fn bare_mac(s: &[char]) -> Option<usize> {
    if !hex_run(s, 12) || !boundary_after(s, 12) {
        return None;
    }
    s[..12].iter().any(|c| !c.is_ascii_digit()).then_some(12)
}

/// 8-4-4-4-12 hex digits joined by `-` or by systemd's `\x2d` escape. Returns the length.
pub(super) fn uuid(s: &[char]) -> Option<usize> {
    let sep_len = if s.get(8) == Some(&'-') {
        1
    } else if s.get(8) == Some(&'\\')
        && s.get(9).is_some_and(|c| c.eq_ignore_ascii_case(&'x'))
        && s.get(10) == Some(&'2')
        && s.get(11).is_some_and(|c| c.eq_ignore_ascii_case(&'d'))
    {
        4
    } else {
        return None;
    };
    let mut at = 0;
    for (g, len) in [8, 4, 4, 4, 12].into_iter().enumerate() {
        if g > 0 {
            let sep = s.get(at..at + sep_len)?;
            if !sep.iter().zip(&s[8..8 + sep_len]).all(|(a, b)| a.eq_ignore_ascii_case(b)) {
                return None;
            }
            at += sep_len;
        }
        if !hex_run(s.get(at..)?, len) {
            return None;
        }
        at += len;
    }
    boundary_after(s, at).then_some(at)
}

/// Four decimal parts of at most 255, then optionally a `:port` that stays. Returns the length of
/// the address alone.
pub(super) fn ipv4(s: &[char]) -> Option<usize> {
    let mut at = 0;
    for part in 0..4 {
        let digits = s[at..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || digits > 3 || s[at..at + digits].iter().collect::<String>().parse::<u16>().ok()? > 255 {
            return None;
        }
        at += digits;
        if part < 3 {
            if s.get(at) != Some(&'.') {
                return None;
            }
            at += 1;
        }
    }
    // A fifth part of one digit is a longer version number, not an address; tcpdump's `a.b.c.d.443`
    // has a port of two or more digits there, which stays.
    if s.get(at) == Some(&'.') && s.get(at + 1).is_some_and(char::is_ascii_digit) {
        let port = s[at + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        let ends = boundary_after(s, at + 1 + port) && s.get(at + 1 + port) != Some(&'.');
        return ((2..=5).contains(&port) && ends).then_some(at);
    }
    boundary_after(s, at).then_some(at)
}

/// Hex groups of at most four digits: eight of them, or a `::` somewhere with at least two
/// non-empty groups and one of three or more digits (so `a::b`, `std::io` and a clock are not
/// addresses), with an IPv4 tail allowed (`::ffff:10.1.2.3`). Returns the length.
pub(super) fn ipv6(s: &[char]) -> Option<usize> {
    let run = s.iter().take_while(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.')).count();
    let mut n = run;
    // A trailing dot or single colon is the sentence's; a trailing `::` is part of the address.
    while n > 0 && (s[n - 1] == '.' || (s[n - 1] == ':' && !(n >= 2 && s[n - 2] == ':'))) {
        n -= 1;
    }
    let token: String = s[..n].iter().collect();
    let compressed = token.contains("::");
    if token.contains(":::") || token.matches("::").count() > 1 || !boundary_after(s, n) {
        return None;
    }
    let (head, tail) = match token.rsplit_once(':') {
        Some((h, t)) if t.contains('.') => (h.to_string(), Some(t)),
        _ => (token.clone(), None),
    };
    if let Some(t) = tail {
        let q: Vec<char> = t.chars().collect();
        if ipv4(&q) != Some(q.len()) {
            return None;
        }
    }
    let groups: Vec<&str> = head.split(':').collect();
    let non_empty: Vec<&&str> = groups.iter().filter(|g| !g.is_empty()).collect();
    let wide = groups.iter().all(|g| g.len() <= 4 && g.bytes().all(|b| b.is_ascii_hexdigit()));
    let want = 8 - usize::from(tail.is_some()) * 2;
    let full = !compressed && groups.len() == want && groups.iter().all(|g| !g.is_empty());
    let ok = wide
        && (full
            || (compressed
                && groups.len() <= want + 1
                && non_empty.len() + usize::from(tail.is_some()) >= 2
                && (tail.is_some() || non_empty.iter().any(|g| g.len() >= 3))));
    ok.then_some(n)
}
