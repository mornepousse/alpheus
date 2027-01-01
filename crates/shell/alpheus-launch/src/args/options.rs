//! The options that take a value: each checked as it is read, the words of a closed list among them.

use super::invocation::Invocation;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::limits::MAX_PROMPT;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use alpheus_ipc::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_ipc::launcher_ipc::verbs::wallpaper::WallpaperVerb;
use std::ffi::OsString;

/// fuzzel's options that `--dmenu` accepts and ignores.
pub(super) const IGNORED: [&str; 3] = ["--placeholder", "--width", "--lines"];

/// The words `--capture` takes, for the usage errors.
const CAPTURE_WORDS: &str = "full, area, area-save, pick, annotate, ocr, record, record-area or stop";

/// `--visible N`: decimal digits only (at most 12, as the wire's numbers), given once.
pub(super) fn set_visible(flags: &mut DmenuFlags, value: &str) -> Result<(), String> {
    if flags.visible.is_some() {
        return Err("--visible given twice".into());
    }
    if value.is_empty() || value.len() > 12 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("--visible takes a number, not {value:?}"));
    }
    flags.visible = value.parse().ok();
    Ok(())
}

/// fuzzel's `--placeholder TEXT`, `--width N`, `--lines N`: checked like fuzzel checks them
/// (a number for the last two), then dropped — the box keeps its own size and shows no
/// placeholder.
pub(super) fn ignored(name: &'static str, value: &str, dmenu_only: &mut Option<&'static str>) -> Result<(), String> {
    if name != "--placeholder" && value.parse::<u32>().is_err() {
        return Err(format!("{name} takes a number, not {value:?}"));
    }
    dmenu_only.get_or_insert(name);
    Ok(())
}

/// The options that take one word of a closed list: `--bar`, `--shield`, `--capture` and `--wallpaper`.
pub(super) fn verb_option<'a>(flag: &str, it: &mut std::iter::Peekable<impl Iterator<Item = &'a OsString>>) -> Result<Invocation, String> {
    Ok(match flag {
        "--bar" => Invocation::Bar(verb_arg(it, "--bar", "toggle, show or hide", BarVerb::parse)?),
        "--shield" => Invocation::Shield(verb_arg(it, "--shield", "on, off, toggle, status or allow", ShieldVerb::parse)?),
        "--capture" => Invocation::Capture(verb_arg(it, "--capture", CAPTURE_WORDS, CaptureVerb::parse)?),
        _ => Invocation::Wallpaper(verb_arg(it, "--wallpaper", "next", WallpaperVerb::parse)?),
    })
}

/// The word after `--dnd` or `--osd`: one of `words` (as `parse` knows them), else a usage message.
pub(super) fn verb_arg<'a, T>(
    it: &mut impl Iterator<Item = &'a OsString>,
    flag: &str,
    words: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<T, String> {
    let value = utf8(it.next().ok_or_else(|| format!("{flag} needs {words}"))?)?;
    parse(value).ok_or_else(|| format!("{flag} takes {words}, not {value:?}"))
}

pub(super) fn utf8(arg: &OsString) -> Result<&str, String> {
    arg.to_str().ok_or_else(|| format!("argument is not valid UTF-8: {}", arg.to_string_lossy()))
}

pub(super) fn set_prompt(slot: &mut Option<String>, value: &str) -> Result<(), String> {
    if slot.is_some() {
        return Err("--prompt given twice".into());
    }
    if value.len() > MAX_PROMPT {
        return Err(format!("prompt longer than {MAX_PROMPT} bytes"));
    }
    *slot = Some(value.to_string());
    Ok(())
}
