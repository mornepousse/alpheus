//! The argv of a voice child: a template with its placeholders filled, whole elements only.
//!
//! Never take a text: a sentence or a transcript reaches a child by standard input, so `fill` has
//! no way to put one in an argv (`tests/guardrails_voice.rs` pins its signature).

use alpheus_config::config::{Speed, VoiceArg};
use std::path::Path;

/// `template` with each element that is exactly `{out}`, `{file}`, `{dir}`, `{speed}` or `{voice}` replaced by the
/// value given for it; an element holding one inside a longer text stays as written (`[voice]` is
/// checked to hold none), and a placeholder with no value stays as it is.
pub fn fill(
    template: &[String],
    out: Option<&Path>,
    file: Option<&Path>,
    dir: Option<&Path>,
    speed: Option<Speed>,
    voice: Option<&VoiceArg>,
) -> Vec<String> {
    template
        .iter()
        .map(|element| match element.as_str() {
            "{out}" if out.is_some() => out.map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
            "{file}" if file.is_some() => file.map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
            "{dir}" if dir.is_some() => dir.map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
            "{speed}" if speed.is_some() => speed.map_or_else(String::new, Speed::text),
            "{voice}" if voice.is_some() => voice.map_or_else(String::new, |v| v.as_os().to_string_lossy().into_owned()),
            _ => element.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
