//! `SettingsAnswer`, what the daemon answers to a `SettingsOp`, and the one call.

use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::backends::settings::SettingsControl;
use crate::backends::settings::verdict::Verdict;
use alpheus_common::backends::result::BResult;

/// What a question brings back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsAnswer {
    Done,
    Verdict(Verdict),
    Text(String),
    Apps(Vec<String>),
}

/// Asks the daemon (the worker's side).
pub fn ask(c: &dyn SettingsControl, op: &SettingsOp) -> BResult<SettingsAnswer> {
    Ok(match op {
        SettingsOp::Set { key, value } => c.set(key, value).map(|()| SettingsAnswer::Done)?,
        SettingsOp::Check { key, value } => SettingsAnswer::Verdict(c.check(key, value)?),
        SettingsOp::Reset(key) => c.reset(key).map(|()| SettingsAnswer::Done)?,
        SettingsOp::ResetPage(page) => c.reset_page(*page).map(|()| SettingsAnswer::Done)?,
        SettingsOp::CheckReset(key) => SettingsAnswer::Verdict(c.check_reset(key)?),
        SettingsOp::CheckResetPage(page) => SettingsAnswer::Verdict(c.check_reset_page(*page)?),
        SettingsOp::Toml(page) => SettingsAnswer::Text(c.toml(*page)?),
        SettingsOp::Apps => SettingsAnswer::Apps(c.apps()?),
    })
}
