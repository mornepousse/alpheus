//! The text a displays snapshot and a desired state travel in, between the
//! daemon and the TUI, as the body of the socket's `outputs` verbs
//! (`launcher_ipc`). Line-based, fields separated by a tab, std only. Text a
//! screen reports (its names) is cleaned before it is written, and what is
//! read is checked: an unknown word, a wrong field count, a count past the
//! caps or a control character is refused, never guessed at.
//!
//! Never:
//! - carry a text as it came: a screen's names are cleaned before they are written and checked
//!   when they are read, so neither side can be fed a control character or an over-long field;
//! - add a dependency: std only, like the socket protocol it travels on.
//!
//! See: docs/features/displays.md ("Using it": the four verbs), docs/cli.md.

pub mod status;
pub mod trial_end;
pub mod trial_state;

use super::active::Active;
use super::mode::Mode;
use super::output::Output;
use super::scale::Scale;
use super::step::Step;

// Re-exported for the control center's `app/displays/mod.rs`, which names them all: with a line per file its imports
// took it to 809 lines for a ceiling of 800 (`size_ceiling::no_production_file_exceeds_its_ceiling`). Other callers
// name the file.
pub use status::Status;
pub use trial_end::TrialEnd;
pub use trial_state::TrialState;

/// Longest body, in bytes, on the wire either way.
pub const MAX_OUTPUTS_BODY: usize = 64 * 1024;

pub const MAX_OUTPUTS: usize = 16;

pub const MAX_MODES: usize = 256;

/// A displays verb's error without `displays` in the daemon's `modules`.
pub const ERROR_OFF: &str = "displays are off in bar.toml";

/// A displays verb's error when the compositor has no output manager, or stopped it.
pub const ERROR_NO_MANAGER: &str = "the compositor has no output management";

/// A keep or a revert to a daemon that never took a try: it restarted, the trial is lost.
pub const ERROR_NO_TRIAL: &str = "no trial in progress (the daemon restarted)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub status: Status,
    pub outputs: Vec<Output>,
    pub trial: TrialState,
}

/// Control characters (tabs and newlines included) become spaces; the length is kept whole, so an
/// identity read back from the wire still matches the daemon's.
fn clean(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn active_field(a: &Option<Active>) -> String {
    match a {
        None => "off".to_string(),
        Some(a) => format!("{} {} {} {} {}", a.mode, a.x, a.y, a.scale.0, a.transform),
    }
}

/// The snapshot as text. Past `MAX_OUTPUTS_BODY` it never drops an output while a mode can go
/// instead: modes leave from the end of the longest list first. Only when no mode is left and the
/// names alone are still too long do the last outputs go.
pub fn encode_snapshot(s: &Snapshot) -> String {
    let mut head = format!("status {}\n", s.status.word());
    head.push_str(&match s.trial {
        TrialState::None => "trial none\n".to_string(),
        TrialState::Busy => "trial busy\n".to_string(),
        TrialState::Open { seconds_left } => format!("trial open {seconds_left}\n"),
        TrialState::Ended(e) => format!("trial ended {}\n", e.word()),
    });
    // Per output: the line without its modes, and the modes' text.
    let mut rows: Vec<(String, Vec<String>)> = s
        .outputs
        .iter()
        .take(MAX_OUTPUTS)
        .map(|o| {
            let fixed = format!(
                "output\t{}\t{}\t{}\t{}\t{}\t",
                clean(&o.name),
                clean(&o.description),
                clean(&o.compositor_description),
                u8::from(o.displaylink),
                active_field(&o.active),
            );
            (fixed, o.modes.iter().take(MAX_MODES).map(Mode::to_string).collect())
        })
        .collect();
    // A line is its fixed part, its modes joined by ',' and '\n'.
    let line_len = |(fixed, modes): &(String, Vec<String>)| fixed.len() + modes.iter().map(|m| m.len() + 1).sum::<usize>().max(1);
    let mut total = head.len() + rows.iter().map(line_len).sum::<usize>();
    while total > MAX_OUTPUTS_BODY {
        let longest = rows.iter().enumerate().filter(|(_, r)| !r.1.is_empty()).max_by_key(|(_, r)| r.1.len()).map(|(i, _)| i);
        match longest {
            Some(i) => {
                let gone = rows[i].1.pop().map_or(0, |m| m.len() + 1);
                // The last mode has no ',' before it, but the line keeps its '\n'.
                total -= if rows[i].1.is_empty() { gone - 1 } else { gone };
            }
            None => match rows.pop() {
                Some(r) => total -= line_len(&r),
                None => break,
            },
        }
    }
    let mut out = head;
    for (fixed, modes) in &rows {
        out.push_str(fixed);
        out.push_str(&modes.join(","));
        out.push('\n');
    }
    out
}

fn lines_of(body: &str) -> Result<Vec<&str>, String> {
    if body.len() > MAX_OUTPUTS_BODY {
        return Err("the displays body is too large".into());
    }
    if body.is_empty() {
        return Ok(Vec::new());
    }
    Ok(body.strip_suffix('\n').unwrap_or(body).split('\n').collect())
}

fn text_field(s: &str) -> Result<String, String> {
    if s.chars().any(char::is_control) {
        return Err("a control character in a text field".into());
    }
    Ok(s.to_string())
}

fn number<T: std::str::FromStr>(s: &str, what: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("{what} is not a number"))
}

fn parse_active(s: &str) -> Result<Option<Active>, String> {
    if s == "off" {
        return Ok(None);
    }
    let f: Vec<&str> = s.split(' ').collect();
    let [mode, x, y, scale, transform] = f.as_slice() else {
        return Err("an active field needs five words".into());
    };
    let scale: u32 = number(scale, "scale")?;
    Ok(Some(Active {
        mode: Mode::parse(mode).ok_or("unreadable mode")?,
        x: number(x, "x")?,
        y: number(y, "y")?,
        scale: Scale(scale),
        transform: number(transform, "transform")?,
    }))
}

fn parse_output(line: &str) -> Result<Output, String> {
    let f: Vec<&str> = line.split('\t').collect();
    let ["output", name, identity, compositor, displaylink, active, modes] = f.as_slice() else {
        return Err("an output line needs seven fields".into());
    };
    let displaylink = match *displaylink {
        "0" => false,
        "1" => true,
        _ => return Err("displaylink is 0 or 1".into()),
    };
    let modes = if modes.is_empty() {
        Vec::new()
    } else {
        let all: Vec<&str> = modes.split(',').collect();
        if all.len() > MAX_MODES {
            return Err("too many modes".into());
        }
        all.into_iter().map(|m| Mode::parse(m).ok_or_else(|| "unreadable mode".to_string())).collect::<Result<_, _>>()?
    };
    Ok(Output {
        name: text_field(name)?,
        description: text_field(identity)?,
        compositor_description: text_field(compositor)?,
        modes,
        displaylink,
        active: parse_active(active)?,
    })
}

pub fn decode_snapshot(body: &str) -> Result<Snapshot, String> {
    let lines = lines_of(body)?;
    let [status, trial, outputs @ ..] = lines.as_slice() else {
        return Err("a snapshot starts with its status and its trial".into());
    };
    let status = status.strip_prefix("status ").and_then(|w| Status::ALL.into_iter().find(|s| s.word() == w)).ok_or("unknown status")?;
    let trial = match trial.strip_prefix("trial ").map(|t| t.split(' ').collect::<Vec<_>>()).as_deref() {
        Some(["none"]) => TrialState::None,
        Some(["busy"]) => TrialState::Busy,
        Some(["open", s]) => TrialState::Open { seconds_left: number(s, "seconds left")? },
        Some(["ended", w]) => TrialState::Ended(TrialEnd::ALL.into_iter().find(|e| e.word() == *w).ok_or("unknown trial word")?),
        _ => return Err("unknown trial line".into()),
    };
    if outputs.len() > MAX_OUTPUTS {
        return Err("too many outputs".into());
    }
    Ok(Snapshot { status, trial, outputs: outputs.iter().map(|l| parse_output(l)).collect::<Result<_, _>>()? })
}

/// The desired state: one `step` line per output, `step\t<name>\t<off | WxH@R x y scale transform>`.
pub fn encode_desired(steps: &[Step]) -> String {
    let mut out = String::new();
    for s in steps.iter().take(MAX_OUTPUTS) {
        out.push_str(&format!("step\t{}\t{}\n", clean(&s.output), active_field(&s.active)));
    }
    out
}

pub fn decode_desired(body: &str) -> Result<Vec<Step>, String> {
    let lines = lines_of(body)?;
    if lines.len() > MAX_OUTPUTS {
        return Err("too many steps".into());
    }
    lines
        .iter()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let ["step", name, active] = f.as_slice() else {
                return Err("a step line needs three fields".to_string());
            };
            Ok(Step { output: text_field(name)?, active: parse_active(active)? })
        })
        .collect()
}
