//! `WpctlSound`, the sound read and changed with `wpctl`, and its two parsers.

use crate::backends::sound::Sound;
use crate::backends::sound::node::AudioNode;
use crate::backends::sound::node_ref::NodeRef;
use crate::backends::sound::status::AudioStatus;
use crate::backends::sound::volume::Volume;
use alpheus_common::backends::error::unparsable;
use alpheus_common::backends::result::{BResult, run_ok};
use alpheus_common::exec::executor::Executor;
use std::sync::Arc;

const TOOL: &str = "wpctl";

pub struct WpctlSound {
    exec: Arc<dyn Executor>,
}

#[derive(PartialEq)]
enum Section {
    Other,
    Sinks,
    Sources,
}

impl WpctlSound {
    pub fn new(exec: Arc<dyn Executor>) -> Self {
        WpctlSound { exec }
    }
}

impl Sound for WpctlSound {
    fn status(&self) -> BResult<AudioStatus> {
        parse_status(&run_ok(&*self.exec, TOOL, &["status"])?)
    }

    fn volume(&self) -> BResult<Volume> {
        parse_get_volume(&run_ok(&*self.exec, TOOL, &["get-volume", "@DEFAULT_AUDIO_SINK@"])?)
    }

    fn set_volume(&self, node: NodeRef, percent: u8) -> BResult<()> {
        let target = node.target();
        let value = format!("{:.2}", f32::from(percent.min(100)) / 100.0);
        // -l 1.0: never beyond 100%, whatever is asked of it.
        run_ok(&*self.exec, TOOL, &["set-volume", "-l", "1.0", &target, &value]).map(|_| ())
    }

    fn set_default(&self, id: u32) -> BResult<()> {
        run_ok(&*self.exec, TOOL, &["set-default", &id.to_string()]).map(|_| ())
    }

    fn toggle_mute(&self, node: NodeRef) -> BResult<()> {
        run_ok(&*self.exec, TOOL, &["set-mute", &node.target(), "toggle"]).map(|_| ())
    }
}

fn to_percent(s: &str) -> Option<u8> {
    let v: f32 = s.parse().ok()?;
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    Some((v * 100.0).round().min(255.0) as u8)
}

/// `Volume: 0.62` or `Volume: 0.62 [MUTED]`.
pub fn parse_get_volume(out: &str) -> BResult<Volume> {
    let rest = out.trim().strip_prefix("Volume:").ok_or_else(|| unparsable(TOOL, "missing `Volume:` prefix"))?;
    let muted = rest.contains("[MUTED]");
    let num = rest.replace("[MUTED]", "");
    let num = num.trim();
    let percent = to_percent(num).ok_or_else(|| unparsable(TOOL, format!("volume `{num}`")))?;
    Ok(Volume { percent, muted })
}

/// A node line, e.g. `*  116. CasqueBT   [vol: 0.62]` (frame already stripped).
fn parse_node(body: &str) -> Option<AudioNode> {
    let (default, rest) = match body.strip_prefix('*') {
        Some(r) => (true, r.trim_start()),
        None => (false, body),
    };
    let (id, rest) = rest.split_once(". ")?;
    let id: u32 = id.trim().parse().ok()?;
    let idx = rest.rfind("[vol:")?;
    let name = rest[..idx].trim().to_string();
    let vol = rest[idx + 5..].trim_end_matches(']').trim();
    let muted = vol.ends_with("MUTED");
    let percent = to_percent(vol.trim_end_matches("MUTED").trim())?;
    Some(AudioNode { id, name, volume: Volume { percent, muted }, default })
}

/// Outputs and inputs from the "Audio" section of `wpctl status`.
pub fn parse_status(out: &str) -> BResult<AudioStatus> {
    const FRAME: [char; 5] = [' ', '│', '├', '└', '─'];
    let mut in_audio = false;
    let mut seen_audio = false;
    let mut section = Section::Other;
    let mut st = AudioStatus::default();
    for line in out.lines() {
        // Top-level titles ("Audio", "Video"…): no indentation.
        if !line.trim().is_empty() && !line.starts_with(FRAME) {
            in_audio = line.trim() == "Audio";
            seen_audio |= in_audio;
            section = Section::Other;
            continue;
        }
        if !in_audio {
            continue;
        }
        let body = line.trim_start_matches(FRAME).trim_end();
        match body {
            "Sinks:" => section = Section::Sinks,
            "Sources:" => section = Section::Sources,
            "Devices:" | "Filters:" | "Streams:" => section = Section::Other,
            _ => {
                if let Some(node) = parse_node(body) {
                    match section {
                        Section::Sinks => st.sinks.push(node),
                        Section::Sources => st.sources.push(node),
                        Section::Other => {}
                    }
                }
            }
        }
    }
    if !seen_audio {
        return Err(unparsable(TOOL, "missing `Audio` section"));
    }
    Ok(st)
}
