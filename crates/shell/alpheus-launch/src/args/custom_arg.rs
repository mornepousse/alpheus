//! `--custom <id>` option collection and validation: `--text`, `--hue`, `--tooltip`, `--ttl`, `--clear`.

use super::invocation::Invocation;
use alpheus_ipc::launcher_ipc::limits::{MAX_CUSTOM_TEXT, MAX_CUSTOM_TOOLTIP};
use alpheus_ipc::launcher_ipc::verbs::custom::{CUSTOM_ID_MAX, CUSTOM_TTL_MAX, CustomHue, CustomVerb, custom_id_ok};

/// Collected `--custom` options before `bind_custom` checks they go with `--custom <id>`.
#[derive(Default)]
pub(super) struct CustomArgs {
    text: Option<String>,
    hue: Option<CustomHue>,
    tooltip: Option<String>,
    ttl: Option<u64>,
    clear: bool,
    /// First `--custom`-only flag seen, for the error when another mode was chosen.
    first: Option<&'static str>,
}

impl CustomArgs {
    pub(super) fn set_text(&mut self, value: &str) -> Result<(), String> {
        if self.text.is_some() {
            return Err("--text given twice".into());
        }
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err("--text must be non-empty single-line text".into());
        }
        if value.len() > MAX_CUSTOM_TEXT {
            return Err(format!("--text is at most {MAX_CUSTOM_TEXT} bytes"));
        }
        self.text = Some(value.to_string());
        self.first.get_or_insert("--text");
        Ok(())
    }

    pub(super) fn set_hue(&mut self, value: &str) -> Result<(), String> {
        if self.hue.is_some() {
            return Err("--hue given twice".into());
        }
        let hue = CustomHue::parse(value).ok_or_else(|| {
            let words = CustomHue::ALL.map(CustomHue::word).join(", ");
            format!("unknown --hue {value:?} (expected {words})")
        })?;
        self.hue = Some(hue);
        self.first.get_or_insert("--hue");
        Ok(())
    }

    pub(super) fn set_tooltip(&mut self, value: &str) -> Result<(), String> {
        if self.tooltip.is_some() {
            return Err("--tooltip given twice".into());
        }
        if value.chars().any(char::is_control) {
            return Err("--tooltip must be single-line text".into());
        }
        if value.len() > MAX_CUSTOM_TOOLTIP {
            return Err(format!("--tooltip is at most {MAX_CUSTOM_TOOLTIP} bytes"));
        }
        self.tooltip = Some(value.to_string());
        self.first.get_or_insert("--tooltip");
        Ok(())
    }

    pub(super) fn set_ttl(&mut self, value: &str) -> Result<(), String> {
        if self.ttl.is_some() {
            return Err("--ttl given twice".into());
        }
        let secs = value
            .parse::<u64>()
            .ok()
            .filter(|s| (1..=CUSTOM_TTL_MAX).contains(s))
            .ok_or_else(|| format!("--ttl takes seconds from 1 to {CUSTOM_TTL_MAX} (got {value:?})"))?;
        self.ttl = Some(secs);
        self.first.get_or_insert("--ttl");
        Ok(())
    }

    pub(super) fn set_clear(&mut self) -> Result<(), String> {
        if self.clear {
            return Err("--clear given twice".into());
        }
        self.clear = true;
        self.first.get_or_insert("--clear");
        Ok(())
    }
}

/// Parses a single printable `--icon` character.
pub(super) fn parse_icon(slot: &mut Option<char>, value: &str) -> Result<(), String> {
    if slot.is_some() {
        return Err("--icon given twice".into());
    }
    let mut chars = value.chars();
    let ch = match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_control() => c,
        _ => return Err("--icon takes a single printable character".into()),
    };
    *slot = Some(ch);
    Ok(())
}

/// Validates a `--custom <id>` identifier.
pub(super) fn parse_custom_id(value: &str) -> Result<String, String> {
    if !custom_id_ok(value) {
        return Err(format!("--custom takes a slot id of 1 to {CUSTOM_ID_MAX} lowercase ASCII letters, digits, '-' or '_'"));
    }
    Ok(value.to_string())
}

/// Validates and binds collected `--custom` options onto `Invocation::Custom`.
pub(super) fn bind_custom(mode: Option<Invocation>, custom: CustomArgs, icon: Option<char>) -> Result<Option<Invocation>, String> {
    let CustomArgs { text, hue, tooltip, ttl, clear, first } = custom;
    match mode {
        Some(Invocation::Custom(CustomVerb::Clear { id })) => {
            if clear {
                if icon.is_some() || text.is_some() || hue.is_some() || tooltip.is_some() || ttl.is_some() {
                    return Err("--clear does not go with --icon, --text, --hue, --tooltip or --ttl".into());
                }
                return Ok(Some(Invocation::Custom(CustomVerb::Clear { id })));
            }
            if icon.is_none() && text.is_none() {
                return Err("--custom needs --text TEXT, --icon GLYPH or --clear".into());
            }
            Ok(Some(Invocation::Custom(CustomVerb::Set {
                id,
                icon,
                text: text.unwrap_or_default(),
                hue,
                tooltip: tooltip.unwrap_or_default(),
                ttl,
            })))
        }
        other => match first {
            Some(flag) => Err(format!("{flag} only goes with --custom")),
            None => Ok(other),
        },
    }
}
