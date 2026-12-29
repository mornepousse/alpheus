//! The e-mail shape: a local part, `@` (or systemd's `\x40`) and a dotted domain, unit instances left alone.

/// Last labels of a systemd unit name.
const UNIT_SUFFIXES: [&str; 11] =
    ["service", "socket", "mount", "timer", "target", "device", "scope", "slice", "path", "swap", "automount"];

pub(super) fn redact_emails(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let local = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-');
    let domain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-');
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut copied = 0; // chars before `copied` are already in `out`
    while i < chars.len() {
        // `@`, or systemd's `\x40` escape of it.
        let marker = if chars[i] == '@' {
            1
        } else if i + 4 <= chars.len()
            && chars[i] == '\\'
            && chars[i + 1].eq_ignore_ascii_case(&'x')
            && chars[i + 2] == '4'
            && chars[i + 3] == '0'
        {
            4
        } else {
            i += 1;
            continue;
        };
        let mut start = i;
        while start > copied && local(chars[start - 1]) {
            start -= 1;
        }
        let mut end = i + marker;
        while end < chars.len() && domain(chars[end]) {
            end += 1;
        }
        // A trailing dot is the sentence's.
        while end > i + marker && chars[end - 1] == '.' {
            end -= 1;
        }
        let host: String = chars[i + marker..end].iter().collect();
        // A templated unit (`getty@tty1.service`, `user@1000.service`) is not an address: an
        // instance name, then the suffix. `mbsync@alice@example.org.service` is one.
        // The instance may hold dots (`openvpn-client@my.vpn.service`); a second `@` before it
        // (the local part is itself preceded by one) makes it an address.
        let unit = marker == 1
            && !(start > 0 && chars[start - 1] == '@')
            && host.rsplit('.').next().is_some_and(|l| UNIT_SUFFIXES.iter().any(|u| l.eq_ignore_ascii_case(u)));
        if start < i && host.contains('.') && !host.starts_with('.') && !unit {
            out.extend(&chars[copied..start]);
            out.push_str("<email>");
            copied = end;
            i = end;
        } else {
            i += marker;
        }
    }
    out.extend(&chars[copied..]);
    out
}
