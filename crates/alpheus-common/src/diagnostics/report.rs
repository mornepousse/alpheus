//! The bug report: a short text built from a fixed list of fields and nothing else, redacted
//! before anyone sees it (so what is shown is exactly what is copied), and held under the copy
//! program's 4 KiB standard-input bound. Pure: the facts come in as plain strings.
//!
//! What it never holds, by construction: an environment, a command line, a boot id, a machine id
//! (replaced if it slipped into a message), a cursor, a pid, a host name. The inputs have no
//! field for them.
//!
//! Never:
//! - add a field the list does not name, and never show one thing and copy another: the redaction
//!   happens before anyone sees the text;
//! - grow past the copy program's one page of standard input (`exec::MAX_INPUT`).
//!
//! See: docs/features/control-center.md ("Diag", the bug report), AGENTS.md ("No private data").

use crate::exec::MAX_INPUT;
use crate::text::clean_line;

mod redact;
use redact::MIN_NAME;
pub use redact::Redactions;

/// Errors kept, after folding duplicates.
const MAX_ERRORS: usize = 40;
/// Longest message kept per error line, in characters.
const MESSAGE_MAX: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportUnit {
    pub unit: String,
    /// "system" or "user".
    pub scope: &'static str,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportLoop {
    pub unit: String,
    pub scope: &'static str,
    pub restarts: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportCrash {
    /// "Nov 20 14:02".
    pub time: String,
    pub exe: String,
    pub signal: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportError {
    /// "21:02:11".
    pub time: String,
    pub ident: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReportInputs {
    /// "2026-11-21 21:40 UTC".
    pub when: String,
    pub alpheus: String,
    /// The first line of `systemctl --version`'s second word onward: "260 (260.5)".
    pub systemd: String,
    pub kernel: String,
    pub compositor: String,
    pub os: String,
    /// `None`: that read failed, and the report says "unknown" rather than "none".
    pub failed: Option<Vec<ReportUnit>>,
    pub loops: Option<Vec<ReportLoop>>,
    pub crashes: Option<Vec<ReportCrash>>,
    /// Oldest first, as the journal prints them.
    pub errors: Option<Vec<ReportError>>,
}

/// A subdivision flag's tag run (U+1F3F4 is already out): up to `FLAG_TAGS` letters, then the cancel tag.
const FLAG_TAGS: usize = 6;

/// `chars` without the code points that draw as nothing yet are copied with the report (it promises
/// the copied text is the shown text): tag characters (U+E0000-E007F) stay only as a short
/// subdivision flag after U+1F3F4, a variation selector only as a single U+FE0E or U+FE0F right
/// after a base, a joiner only singly, and the other default-ignorable code points go. Emoji
/// sequences that render (flags, ZWJ families, keycaps) are left whole. Only the report does this:
/// `clean_line` serves the screens too, where these code points shape text and carry no copy.
fn without_hidden(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut prev: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        let tag = |c: char| ('\u{e0000}'..='\u{e007f}').contains(&c);
        let keep = match c {
            '\u{1f3f4}' => {
                // Take the tag run whole: it stays only when it is a real flag.
                let run = chars[i..].iter().take_while(|&&t| tag(t)).count();
                let t = &chars[i..i + run];
                let flag = t.len() >= 2
                    && t.len() <= FLAG_TAGS + 1
                    && t[t.len() - 1] == '\u{e007f}'
                    && t[..t.len() - 1].iter().all(|&t| ('\u{e0020}'..='\u{e007e}').contains(&t));
                out.push(c);
                if flag {
                    out.extend(t);
                }
                i += run;
                prev = Some(if flag { '\u{e007f}' } else { c });
                continue;
            }
            '\u{fe0e}' | '\u{fe0f}' => prev.is_some_and(|p| !hidden_mark(p)),
            // A joiner follows a base or one kept selector (🏳️‍🌈), never another joiner.
            '\u{200c}' | '\u{200d}' => prev.is_some_and(|p| !hidden_mark(p) || p == '\u{fe0f}'),
            c if tag(c) => false,
            c => !hidden_mark(c),
        };
        if keep {
            out.push(c);
            prev = Some(c);
        }
    }
    out
}

/// Marks that draw as nothing and may not follow one another or start a run: selectors, joiners and
/// the ignorable fillers.
fn hidden_mark(c: char) -> bool {
    matches!(
        c,
        '\u{034f}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{180b}'..='\u{180f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{2065}'
            | '\u{fff0}'..='\u{fff8}'
            | '\u{200c}'
            | '\u{200d}'
            | '\u{206a}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{ffa0}'
            | '\u{e0080}'..='\u{e0fff}'
    )
}

/// `s` cleaned, redacted, and only then cut to `max` characters: a name straddling the cut would
/// otherwise survive in pieces. Invisible text is dropped first (`without_hidden`).
fn safe(r: &Redactions, s: &str, max: usize) -> String {
    let cleaned = clean_line(s, usize::MAX);
    clean_line(&r.apply(&without_hidden(&cleaned)), max)
}

/// Identical errors (same identifier and message, after redaction) folded into one with a count,
/// ordered by their latest occurrence.
fn fold(errors: &[ReportError], r: &Redactions) -> Vec<(ReportError, usize)> {
    let mut out: Vec<(ReportError, usize)> = Vec::new();
    for e in errors {
        let e = ReportError { time: e.time.clone(), ident: safe(r, &e.ident, 40), message: safe(r, &e.message, MESSAGE_MAX) };
        let seen = out.iter().position(|(o, _)| o.ident == e.ident && o.message == e.message);
        let count = seen.map_or(1, |i| out.remove(i).1 + 1);
        out.push((e, count));
    }
    out
}

fn fixed_part(i: &ReportInputs, r: &Redactions) -> Vec<String> {
    let mut lines = vec![format!("alpheus diagnostics report, {}", i.when)];
    let mut versions = vec![format!("alpheus {}", i.alpheus)];
    for (label, v) in [("systemd", &i.systemd), ("kernel", &i.kernel)] {
        if !v.is_empty() {
            versions.push(format!("{label} {v}"));
        }
    }
    for v in [&i.compositor, &i.os] {
        if !v.is_empty() {
            versions.push(v.clone());
        }
    }
    lines.push(versions.join(" · "));
    let list = |label: &str, items: Option<Vec<String>>| match items {
        None => format!("{label}: unknown"),
        Some(items) if items.is_empty() => format!("{label}: none"),
        Some(items) => format!("{label}: {}", items.join("; ")),
    };
    lines.push(list(
        "Failed units",
        i.failed.as_ref().map(|v| v.iter().map(|u| format!("{} ({}: {})", u.unit, u.scope, safe(r, &u.description, 60))).collect()),
    ));
    lines.push(list(
        "Restarting in a loop",
        i.loops.as_ref().map(|v| v.iter().map(|l| format!("{} ({}, {} restarts)", l.unit, l.scope, l.restarts)).collect()),
    ));
    lines.push(list(
        "Crashes (7 days)",
        i.crashes.as_ref().map(|v| v.iter().map(|c| format!("{} {} {}", c.time, safe(r, &c.exe, 80), c.signal)).collect()),
    ));
    // The fields that were not cut above are redacted as whole lines.
    lines.iter().map(|l| r.apply(l)).collect()
}

/// The report with the latest `keep` of `folded` (None: the errors could not be read).
fn with_errors(fixed: &[String], folded: Option<&[(ReportError, usize)]>, keep: usize) -> String {
    let mut lines: Vec<String> = fixed.to_vec();
    match folded {
        None => lines.push("Errors this boot: unknown".to_string()),
        Some([]) => lines.push("Errors this boot: none".to_string()),
        Some(folded) => {
            let total = folded.len();
            let shown = &folded[total - keep.min(total)..];
            lines.push(if shown.len() == total {
                format!("Errors this boot (latest {total}, duplicates folded):")
            } else if keep == 0 {
                // Too long for the heading below: a shorter line that still says what was read.
                format!("Errors this boot: latest 0 of {total}, cut")
            } else {
                format!("Errors this boot (latest {} of {total}, older ones cut):", shown.len())
            });
            for (e, n) in shown {
                let times = if *n > 1 { format!(" (×{n})") } else { String::new() };
                lines.push(format!(" {} {}: {}{times}", e.time, e.ident, e.message));
            }
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// The report: the fixed part, then the latest 40 folded errors, in at most `MAX_INPUT` bytes.
/// Every field is redacted before it is cut, so what is shown and copied is what was redacted.
/// Over the bound, the oldest errors go first and the errors heading says how many are left;
/// only if the fixed part alone is over it, it is cut on a line boundary with `… cut`.
pub fn build(i: &ReportInputs, r: &Redactions) -> String {
    let fixed = fixed_part(i, r);
    let mut folded = i.errors.as_deref().map(|e| fold(e, r));
    if let Some(f) = &mut folded
        && f.len() > MAX_ERRORS
    {
        // "latest 40": the heading counts what was kept after the folding, not what came before.
        f.drain(..f.len() - MAX_ERRORS);
    }
    let count = folded.as_ref().map_or(0, Vec::len);
    for keep in (0..=count).rev() {
        let text = with_errors(&fixed, folded.as_deref(), keep);
        if text.len() <= MAX_INPUT {
            return text;
        }
    }
    // The fixed part alone is too long.
    let mut out = String::new();
    for line in with_errors(&fixed, folded.as_deref(), 0).lines() {
        if out.len() + line.len() + 1 + "… cut\n".len() > MAX_INPUT {
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("… cut\n");
    out
}

fn utc_tm(secs: u64) -> libc::tm {
    let t = libc::time_t::try_from(secs).unwrap_or(0);
    // SAFETY: gmtime_r writes only into the zeroed `tm` owned here.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&t, &mut tm);
        tm
    }
}

/// "2026-11-21 21:40 UTC".
pub fn utc_stamp(secs: u64) -> String {
    let tm = utc_tm(secs);
    format!("{:04}-{:02}-{:02} {:02}:{:02} UTC", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// "21:02:11" in UTC (the report says UTC once, in its first line).
pub fn utc_clock(secs: u64) -> String {
    let tm = utc_tm(secs);
    format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// "Nov 20 14:02" in UTC.
pub fn utc_month_day(secs: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let tm = utc_tm(secs);
    format!("{} {:>2} {:02}:{:02}", MONTHS[usize::try_from(tm.tm_mon).unwrap_or(0) % 12], tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// What the report and its redactions need to know about this machine and this user.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostFacts {
    pub kernel: String,
    pub os: String,
    pub users: Vec<String>,
    pub homes: Vec<String>,
    pub host: Option<String>,
    pub machine_id: Option<String>,
}

/// The `release` field of a `uname(2)` answer: never the node name next to it.
pub fn release_of(u: &libc::utsname) -> String {
    // SAFETY: `release` is a NUL-terminated array the kernel filled.
    let c = unsafe { std::ffi::CStr::from_ptr(u.release.as_ptr()) };
    clean_line(&c.to_string_lossy(), 64)
}

/// `PRETTY_NAME` of an os-release file's text (quotes removed).
pub fn os_pretty(os_release: &str) -> String {
    os_release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| clean_line(v.trim().trim_matches('"').trim_matches('\''), 80))
        .unwrap_or_default()
}

/// The real name (the first comma-separated field of GECOS) and each word of it of
/// `MIN_NAME` characters or more.
fn real_name_words(gecos: &str) -> Vec<String> {
    let name = gecos.split(',').next().unwrap_or("").trim();
    let mut out = Vec::new();
    if !name.is_empty() {
        out.push(name.to_string());
        out.extend(name.split_whitespace().filter(|w| w.chars().count() >= MIN_NAME).map(str::to_string));
    }
    out
}

impl HostFacts {
    /// Reads them: `uname`, `/etc/os-release`, `$USER`, `$HOME`, the passwd entry, the host name and
    /// the machine id. Small files, read once per report.
    pub fn gather() -> HostFacts {
        // SAFETY: uname fills the zeroed struct owned here.
        let kernel = unsafe {
            let mut u: libc::utsname = std::mem::zeroed();
            if libc::uname(&mut u) == 0 { release_of(&u) } else { String::new() }
        };
        let read = |p: &str| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let (mut users, mut homes) = (Vec::new(), Vec::new());
        for var in ["USER", "LOGNAME"] {
            users.extend(std::env::var(var).ok());
        }
        homes.extend(std::env::var("HOME").ok());
        // SAFETY: getpwuid_r writes into the buffers owned here; the strings are copied at once.
        // A buffer too small answers ERANGE: retried bigger, up to 64 KiB.
        unsafe {
            let mut size = 2048;
            while size <= 65536 {
                let mut pwd: libc::passwd = std::mem::zeroed();
                let mut buf = vec![0 as libc::c_char; size];
                let mut found: *mut libc::passwd = std::ptr::null_mut();
                let rc = libc::getpwuid_r(libc::geteuid(), &mut pwd, buf.as_mut_ptr(), buf.len(), &mut found);
                if rc == libc::ERANGE {
                    size *= 2;
                    continue;
                }
                if rc == 0 && !found.is_null() {
                    users.push(std::ffi::CStr::from_ptr(pwd.pw_name).to_string_lossy().into_owned());
                    homes.push(std::ffi::CStr::from_ptr(pwd.pw_dir).to_string_lossy().into_owned());
                    // The real name (the first comma-separated field of GECOS), when there is one.
                    if !pwd.pw_gecos.is_null() {
                        let gecos = std::ffi::CStr::from_ptr(pwd.pw_gecos).to_string_lossy().into_owned();
                        users.extend(real_name_words(&gecos));
                    }
                }
                break;
            }
        }
        HostFacts {
            kernel,
            os: read("/etc/os-release").map(|s| os_pretty(&s)).unwrap_or_default(),
            users,
            homes,
            host: read("/proc/sys/kernel/hostname"),
            machine_id: read("/etc/machine-id"),
        }
    }

    /// A host name that is one of the words of the distribution's own name (`nixos` on NixOS, the
    /// installer's default) is no secret, and replacing it would shred `NixOS 25.05` and the store
    /// paths: it is left out. So is the first label of a qualified one (`nixos.lan`), which would
    /// shred the same words; the whole name is still replaced. Without an os name, `nixos` and
    /// `localhost` stand in.
    pub fn redactions(&self) -> Redactions {
        let words: Vec<&str> = self.os.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let common = |label: &str| {
            let label = label.trim();
            if words.is_empty() {
                ["nixos", "localhost"].iter().any(|w| w.eq_ignore_ascii_case(label))
            } else {
                words.iter().any(|w| w.eq_ignore_ascii_case(label))
            }
        };
        let host = self.host.as_deref().filter(|h| !common(h));
        let short = host.is_none_or(|h| h.split_once('.').is_none_or(|(first, _)| !common(first)));
        Redactions::build(&self.users, &self.homes, host, short, self.machine_id.as_deref())
    }
}

#[cfg(test)]
mod tests;
