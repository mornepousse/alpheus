//! `--osd show` option collection and validation: `--level`, `--label`, `--word`, `--icon`.

use super::invocation::Invocation;
use alpheus_ipc::launcher_ipc::limits::{MAX_OSD_LABEL, MAX_OSD_WORD};
use alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow;

/// Collected `--osd show` options before `bind_osd` checks they go with `--osd show`.
#[derive(Default)]
pub(super) struct OsdArgs {
    icon: Option<char>,
    level: Option<u8>,
    label: Option<String>,
    word: Option<String>,
    /// First `--osd show`-only flag seen, for the error when another mode was chosen.
    first: Option<&'static str>,
}

impl OsdArgs {
    pub(super) fn set_icon(&mut self, value: &str) -> Result<(), String> {
        if self.icon.is_some() {
            return Err("--icon given twice".into());
        }
        let mut chars = value.chars();
        let ch = match (chars.next(), chars.next()) {
            (Some(c), None) if !c.is_control() => c,
            _ => return Err("--icon takes a single printable character".into()),
        };
        self.icon = Some(ch);
        self.first.get_or_insert("--icon");
        Ok(())
    }

    pub(super) fn set_level(&mut self, value: &str) -> Result<(), String> {
        if self.level.is_some() {
            return Err("--level given twice".into());
        }
        let pct = value
            .parse::<u8>()
            .ok()
            .filter(|&p| p <= 100)
            .ok_or_else(|| format!("--level takes a percentage from 0 to 100 (got {value:?})"))?;
        self.level = Some(pct);
        self.first.get_or_insert("--level");
        Ok(())
    }

    pub(super) fn set_label(&mut self, value: &str) -> Result<(), String> {
        if self.label.is_some() {
            return Err("--label given twice".into());
        }
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err("--label must be non-empty single-line text".into());
        }
        if value.len() > MAX_OSD_LABEL {
            return Err(format!("--label is at most {MAX_OSD_LABEL} bytes"));
        }
        self.label = Some(value.to_string());
        self.first.get_or_insert("--label");
        Ok(())
    }

    pub(super) fn set_word(&mut self, value: &str) -> Result<(), String> {
        if self.word.is_some() {
            return Err("--word given twice".into());
        }
        if value.chars().any(char::is_control) {
            return Err("--word must be single-line text".into());
        }
        if value.len() > MAX_OSD_WORD {
            return Err(format!("--word is at most {MAX_OSD_WORD} bytes"));
        }
        self.word = Some(value.to_string());
        self.first.get_or_insert("--word");
        Ok(())
    }
}

/// Validates and binds collected `--osd show` options onto `Invocation::OsdShow`.
pub(super) fn bind_osd(mode: Option<Invocation>, osd: OsdArgs) -> Result<Option<Invocation>, String> {
    let OsdArgs { icon, level, label, word, first } = osd;
    match mode {
        Some(Invocation::OsdShow(_)) => match (level, label, word) {
            (Some(_), Some(_), _) => Err("--level and --label do not go together".into()),
            (Some(_), _, Some(_)) => Err("--level and --word do not go together".into()),
            (Some(percent), None, None) => Ok(Some(Invocation::OsdShow(OsdShow::Level { icon, percent }))),
            (None, Some(label), word) => Ok(Some(Invocation::OsdShow(OsdShow::Text { icon, label, word: word.unwrap_or_default() }))),
            (None, None, _) => Err("--osd show needs --level <0..100> or --label TEXT".into()),
        },
        other => match first {
            Some(flag) => Err(format!("{flag} only goes with --osd show")),
            None => Ok(other),
        },
    }
}
