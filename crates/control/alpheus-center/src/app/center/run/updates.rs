//! What the worker's answers do to the `App`. A read is stored, an action's answer becomes a
//! message and a toast, and the toast list is bounded.
//!
//! Never: touch the terminal, or read the clock (`now` comes from the caller).

use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::{bluetooth, displays, network};
use crate::app::center::{App, TOAST_TTL};
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::diagnostics::query::scope::Scope;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::command::profile_label;
use crate::state::item::Item;
use crate::state::item::toggle_id::{ToggleId, toggle_label};
use crate::state::labels::{op_label, update_domain};
use crate::state::toast::Toast;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::result::BResult;
use std::time::Instant;

impl App {
    /// Applies one answer from the worker: stores a read, or finishes an action.
    pub fn on_update(&mut self, u: Update, now: Instant) {
        if let Update::Answered(n) = u {
            self.unanswered = self.unanswered.saturating_sub(n);
            return;
        }
        if let Some(d) = update_domain(&u)
            && self.is_pending(d)
        {
            // Stale read: an action on this domain is in progress. A displays trial's end
            // is reported once, so it is still told; only the outputs are dropped.
            if let Update::Displays(Ok(s)) = u {
                self.trial_read(s.trial, now);
            }
            return;
        }
        // On the Diag overview a read can add or drop rows above the cursor: a selected unit stays
        // selected (`r` and `c` act on it), never whatever slid into its place. The other rows keep
        // their place: the first read must not carry the cursor off the top.
        let keep = match self.focused() {
            Some(item @ (Item::Diag(DiagItem::Failed(..) | DiagItem::Loop(..)) | Item::Setting(_))) => Some(item),
            _ => None,
        };
        if let Some(u) = self.data.store(u) {
            self.route_update(u, now);
        }
        if let Some(kept) = keep
            && let Some(i) = self.items().iter().position(|i| *i == kept)
        {
            self.focus = i;
        }
        self.clamp_focus();
    }

    /// The update the store kept, to the part of the app it is about.
    fn route_update(&mut self, u: Update, now: Instant) {
        match u {
            Update::Displays(r) => self.displays_read(r, now),
            Update::Failed(Scope::System, r) => self.diag.failed_system.set(r),
            Update::Failed(Scope::User, r) => self.diag.failed_user.set(r),
            Update::Health(h) => self.diag.health = Some(h),
            Update::Diag(read, result) => self.diag_update(read, result, now),
            Update::Poke(answer) => self.diag.daemon = Some(answer),
            // A theme key's change or reset belongs to the Appearance tab, whatever tab is shown.
            Update::Done(op @ Op::Settings(SettingsOp::Set { key, .. } | SettingsOp::Reset(key)), r) if key.starts_with("theme.") => {
                self.op_answered(&op);
                self.appearance_done(r.map_err(|e| e.to_string()), now);
            }
            u @ (Update::Settings(_) | Update::SettingsAnswer(..) | Update::Done(Op::Settings(_), _)) => self.settings_update(u, now),
            Update::Done(op @ (Op::TryDisplays(_) | Op::KeepDisplays | Op::RevertDisplays), r) => {
                self.op_answered(&op);
                self.displays_done(op, r, now);
            }
            Update::Done(op @ Op::NightSet(_), r) => {
                self.op_answered(&op);
                displays::night_done(self, r, now);
            }
            Update::Done(op, r) => {
                if matches!(op, Op::BtConnect { .. }) {
                    self.data.bt_busy = None;
                }
                self.op_answered(&op);
                self.op_done(op, r, now);
            }
            Update::Superseded(op) => self.op_answered(&op),
            // The plain reads `Data::store` keeps, and `Answered`, counted in `on_update`: named, so a
            // new variant must be placed. One arm (the lint refuses the same body twice), its patterns
            // kept by hand in rows of five.
            #[rustfmt::skip]
            Update::Answered(_)
            | Update::Volume(_) | Update::Brightness(_) | Update::Network(_) | Update::Bluetooth(_) | Update::Paired(_)
            | Update::Dnd(_) | Update::KeepAwake(_) | Update::Kbd(_) | Update::NightQuick(_) | Update::Profiles(_)
            | Update::Audio(_) | Update::Battery(_) | Update::Shield(_) | Update::NightAuto(_) | Update::Airplane(_)
            | Update::Vpn(_) | Update::Wifi(_) | Update::Portal(_) => {}
        }
    }

    /// An action got its answer: a message, and a new read of the tab, except after a slider that
    /// succeeded (a failed slider is re-read too, which cancels the optimistic display).
    pub(in crate::app) fn op_done(&mut self, op: Op, r: BResult<()>, now: Instant) {
        match r {
            Ok(()) => {
                self.status.error = None;
                if let Some(msg) = self.success_message(&op) {
                    self.status.last = Some(msg.clone());
                    self.toast(msg, false, now);
                }
                // Sliders: the displayed value is already correct; reading
                // again mid-drag would make the slider jump.
                if !matches!(op, Op::SetVolume(..) | Op::SetBrightness(_) | Op::SetKbd(..)) {
                    self.refresh_tab(now);
                }
            }
            Err(e) => {
                // A queued restart that outlived the 2 s limit may well have worked.
                let msg = match (&op, &e) {
                    (Op::UnitUser(..), BackendError::Timeout { .. }) => {
                        "systemctl is not responding; the list will show the result".to_string()
                    }
                    // Joining a network or bringing a VPN up outlives the 2 s limit; NetworkManager carries on.
                    (Op::WifiEnter(_) | Op::Vpn { .. }, BackendError::Timeout { .. }) => {
                        "nmcli is not responding; the list will show the result".to_string()
                    }
                    _ => format!("{}: {e}", op_label(&op)),
                };
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
                self.refresh_tab(now); // cancels the optimistic display
            }
        }
        if matches!(op, Op::UnitUser(..)) {
            self.requests.push(Request::Do(Op::FailedRefresh)); // the bar's count follows at once
        }
    }

    /// The toast an action's success shows; none for the ones that have nothing to say.
    pub(in crate::app) fn success_message(&self, op: &Op) -> Option<String> {
        let onoff = |id: ToggleId, b: bool| format!("{}: {}", toggle_label(id), if b { "on" } else { "off" });
        Some(match op {
            Op::SetVolume(..)
            | Op::SetBrightness(_)
            | Op::SetKbd(..)
            | Op::ToggleMute(_)
            | Op::TryDisplays(_)
            | Op::KeepDisplays
            | Op::RevertDisplays
            | Op::NightSet(_)
            | Op::FailedRefresh
            | Op::Settings(_) => {
                return None;
            }
            Op::SetDefault(id) => {
                let a = self.data.audio.ready()?;
                match a.sinks.iter().find(|n| n.id == *id) {
                    Some(n) => format!("Output: {}", n.name),
                    None => format!("Input: {}", a.sources.iter().find(|n| n.id == *id)?.name),
                }
            }
            Op::SetWifi(b) => onoff(ToggleId::Wifi, *b),
            Op::SetBluetooth(b) => onoff(ToggleId::Bluetooth, *b),
            Op::BtConnect { mac, on } => bluetooth::connect_message(self, mac, *on),
            Op::SetAirplane(b) => onoff(ToggleId::Airplane, *b),
            Op::Vpn { uuid, up } => self.vpn_message(uuid, *up)?,
            Op::WifiEnter(e) => network::wifi::enter_message(e),
            Op::WifiRescan | Op::WifiShare(_) | Op::PortalLogin => return None,
            Op::SetDnd(b) => onoff(ToggleId::Dnd, *b),
            Op::SetDndUntil(_) => onoff(ToggleId::Dnd, true),
            Op::ToggleKeepAwake { now_on } => onoff(ToggleId::KeepAwake, *now_on),
            Op::ToggleNightLight { now_on } => onoff(ToggleId::NightLight, *now_on),
            Op::SetProfile(p) => format!("Profile: {}", profile_label(p)),
            Op::Power(a) => a.label().to_string(),
            Op::PowerEntry(i) => self.session.power.entry.get(*i)?.name.clone(),
            Op::BatteryAsk(true) => "Charging to 100 %".to_string(),
            Op::BatteryAsk(false) => "Limit kept".to_string(),
            Op::UnitUser(UnitAction::Restart, unit) => format!("Restart queued: {unit}"),
            Op::UnitUser(UnitAction::ResetFailed, unit) => format!("Cleared: {unit}"),
            Op::ShieldToggle => "Shield: asked".to_string(),
            Op::ShieldAllow(_) => "USB device: allow asked".to_string(),
            Op::Copy { .. } => "Copied to the clipboard".to_string(),
        })
    }

    /// Shows `text` in the corner; at most three at once, the oldest goes first.
    pub(in crate::app) fn toast(&mut self, text: String, error: bool, now: Instant) {
        self.toasts.push(Toast { text, error, until: now + TOAST_TTL });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }
}
