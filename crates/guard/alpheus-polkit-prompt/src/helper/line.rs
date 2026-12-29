//! The line protocol of polkit's authentication helper, as libpolkit-agent speaks it.
//!
//! The helper writes one `g_strescape`d line per event: `PAM_PROMPT_ECHO_OFF <text>`,
//! `PAM_PROMPT_ECHO_ON <text>`, `PAM_ERROR_MSG <text>`, `PAM_TEXT_INFO <text>`, `SUCCESS` or
//! `FAILURE`; the agent answers a prompt with the bytes and a `\n`, which the helper reads with
//! `fgets(buf, 512)`, hence at most 510 bytes. Read in polkit 127: `src/polkitagent/
//! polkitagentsession.c` (the agent side) and `polkitagenthelper-pam.c` (the helper side).
//! This file only parses and frames; the socket or the pipe is the caller's.
//!
//! Never:
//! - derive `Debug` on `HelperLine`: it can carry PAM text, which no log may show;
//! - trust the helper: an unknown line is a failure, and a line that never ends poisons the buffer.
//!
//! See: docs/features/polkit.md.

#[derive(PartialEq, Eq)]
pub enum HelperLine {
    EchoOff(String),
    EchoOn(String),
    Error(String),
    Info(String),
    Success,
    Failure,
}

/// `g_strcompress`: `\n \t \r \b \f \v \\ \"`, `\ooo` octal (one to three digits); any other
/// escaped byte stands for itself; a trailing lone `\` is dropped.
pub fn unescape(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            out.push(s[i]);
            i += 1;
            continue;
        }
        i += 1;
        let Some(&c) = s.get(i) else { break };
        i += 1;
        match c {
            b'0'..=b'7' => {
                let mut v = u32::from(c - b'0');
                let mut digits = 1;
                while digits < 3 && s.get(i).is_some_and(|d| (b'0'..=b'7').contains(d)) {
                    v = v * 8 + u32::from(s[i] - b'0');
                    i += 1;
                    digits += 1;
                }
                // g_strcompress keeps the low byte.
                out.push((v & 0xff) as u8);
            }
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0c),
            b'v' => out.push(0x0b),
            other => out.push(other),
        }
    }
    out
}

/// One helper line, without its `\n`. Anything unknown is a `Failure`.
pub fn parse_line(line: &[u8]) -> HelperLine {
    // Exactly as libpolkit-agent: the bare words only as the whole line, the text kinds only
    // with their trailing space.
    match line {
        b"SUCCESS" => return HelperLine::Success,
        b"FAILURE" => return HelperLine::Failure,
        _ => {}
    }
    let text = |rest: &[u8]| String::from_utf8_lossy(&unescape(rest)).into_owned();
    if let Some(rest) = line.strip_prefix(b"PAM_PROMPT_ECHO_OFF ") {
        HelperLine::EchoOff(text(rest))
    } else if let Some(rest) = line.strip_prefix(b"PAM_PROMPT_ECHO_ON ") {
        HelperLine::EchoOn(text(rest))
    } else if let Some(rest) = line.strip_prefix(b"PAM_ERROR_MSG ") {
        HelperLine::Error(text(rest))
    } else if let Some(rest) = line.strip_prefix(b"PAM_TEXT_INFO ") {
        HelperLine::Info(text(rest))
    } else {
        HelperLine::Failure
    }
}
