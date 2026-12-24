//! The portal's color-scheme as a session-bus client: the one match rule and the one `ReadOne`, then
//! the changes. The theme decisions (the mode in effect, the mode file, the hooks) are the daemon's
//! `appearance` module; this file only speaks the wire and keeps the portal's last word.
//!
//! Calls and decoding reuse the tray's typed allowlist (`Call::ReadOne`, `codec`): one pending
//! table, one deadline rule, and this file never names the dbus crate.
//!
//! See: docs/features/themes.md (the mode and how it is followed).

use crate::codec::reply::Reply;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::call_id::CallId;
use crate::wire::outbox::Outbox;
use alpheus_base::log::write as log;
use alpheus_common::theme::mode::Mode;
use alpheus_common::theme::settings::mode_setting::portal_mode;

/// The one match rule: `SettingChanged` from whoever owns the portal's name, for color-scheme only.
pub const SETTING_RULE: &str = "type='signal',sender='org.freedesktop.portal.Desktop',path='/org/freedesktop/portal/desktop',interface='org.freedesktop.portal.Settings',member='SettingChanged',arg0='org.freedesktop.appearance',arg1='color-scheme'";

/// What the portal said about color-scheme, and the read still waiting for its answer.
#[derive(Debug, Default)]
pub struct Appearance {
    /// The ReadOne in flight: None once answered, failed or timed out.
    read: Option<CallId>,
    /// The portal's last word; None until it speaks, and for good when it is absent.
    portal: Option<Mode>,
}

fn name(m: Mode) -> &'static str {
    match m {
        Mode::Dark => "dark",
        Mode::Light => "light",
    }
}

fn why(e: &CallError) -> &'static str {
    e.word()
}

impl Appearance {
    /// The match rule first (sent with no reply: nothing pending for it), so no change slips between
    /// the read and the rule; then the one ReadOne (pending, 2 s deadline).
    pub fn start(out: &mut impl Outbox) -> Appearance {
        out.send(Call::AddMatch { rule: SETTING_RULE.to_string() });
        let read = out.call(Call::ReadOne);
        Appearance { read: Some(read), portal: None }
    }

    pub fn owns(&self, id: CallId) -> bool {
        self.read == Some(id)
    }

    /// ReadOne's answer, or its timeout: Some(mode) when the portal's word changes. A failure is
    /// one log line and None: the effective mode stays dark (`effective_mode(Auto, None)`).
    pub fn answer(&mut self, id: CallId, result: Result<Reply, CallError>) -> Option<Mode> {
        if !self.owns(id) {
            return None;
        }
        self.read = None;
        match result {
            Ok(Reply::ColorScheme(value)) => self.changed(value),
            Ok(_) => {
                log("appearance: no portal (unexpected answer); dark");
                None
            }
            Err(e) => {
                log(&format!("appearance: no portal ({}); dark", why(&e)));
                None
            }
        }
    }

    /// A color-scheme value (ReadOne or SettingChanged): Some(mode) only when it changes.
    pub fn changed(&mut self, value: u32) -> Option<Mode> {
        let mode = portal_mode(value);
        if self.portal == Some(mode) {
            return None;
        }
        self.portal = Some(mode);
        log(&format!("appearance: the portal says {}", name(mode)));
        Some(mode)
    }

    pub fn portal(&self) -> Option<Mode> {
        self.portal
    }
}
