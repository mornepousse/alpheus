//! The notifications module on the daemon's state: the server's start, the bell and Clear all.
//!
//! It also has the battery and failed-units notices, and the `alpheus-launch` verbs.
//!
//! Never:
//! - start a thread or run a command (a guardrail, `the_tray_spawns_no_thread`, covers this file);
//! - treat an alert or a notice as given while the server does not hold the name: `failed_deliver`
//!   pass `serving` (the battery's reading too, in the root's `on_bar_message`), and what is held
//!   back is offered again when the server starts serving;
//! - panic (clippy denies it, see `lib.rs`).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("A battery alert is given only while the server serves").

use crate::features::dnd::dnd_end_unix;
use crate::features::notify::{Notifications, Posting};
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_notify::notify::center::Center;
use alpheus_session_bus::conn::bus_output::BusOutput;
use alpheus_session_bus::conn::bus_user::BusUser;
use alpheus_session_bus::conn::hosting::Host;
use alpheus_vocab::notify::notify_view::NotifyView;

/// What the notifications module asks of the root (`map_notify`, startup/route/outs.rs): the answer
/// of a verb (the socket, the tools menu, the quick panel's detail) and the panel's own row.
#[must_use]
#[derive(Debug, PartialEq)]
pub(crate) enum Out {
    /// Answered by the leaf: a refusal, or a request that is not its own.
    Reply(Reply),
    /// Do-not-disturb to change, with the end `dnd_end_unix` allowed.
    Dnd(DndVerb, Option<u64>),
    /// Every notification goes.
    Clear,
    /// The do-not-disturb row of a panel was used (`who` names it in the log): the other state,
    /// whatever the module list says, the user being at the panel.
    DndToggle(&'static str),
}

/// The bell's log lines for a new view: what changed (both, for the first view: `before` is None
/// then). The headless tests wait on them.
pub fn bell_lines(before: Option<NotifyView>, after: NotifyView) -> Vec<&'static str> {
    let mut lines = Vec::new();
    if before.map(|b| b.serving) != Some(after.serving) {
        lines.push(if after.serving { "bell: serving" } else { "bell: not serving" });
    }
    if before.map(|b| b.dnd) != Some(after.dnd) {
        lines.push(if after.dnd { "bell: dnd on" } else { "bell: dnd off" });
    }
    lines
}

impl App {
    /// The notifications server, once, at startup (`wanted`: in `modules`), on the session bus:
    /// opened here or joined. Without the module: nothing, no RequestName.
    pub(crate) fn start_notifications(&mut self, wanted: bool) {
        match self.bus.host(wanted) {
            Host::Nothing => {}
            Host::NoBus => {
                log("notifications: no session bus");
                self.bell_without_server();
            }
            Host::OnBus | Host::OwnBus => {
                if self.bus.conn().is_none() && !self.open_bus(BusUser::Notifications) {
                    self.bell_without_server();
                    return;
                }
                if let Some(conn) = self.bus.conn_mut() {
                    conn.start_notifications(Center::new(&self.bar.config.notifications, self.dnd.on()));
                }
                log(if self.bus.carries_tray() {
                    "notifications: on the tray's session bus"
                } else {
                    "notifications: on the bar's session bus"
                });
                // Its RequestName is pending (the deadline timer), its first view deferred.
                self.bus_output(BusOutput::default());
            }
        }
    }

    /// In `modules` with no server (no session bus, or its link failed): the bell is drawn muted
    /// ("not serving"), its middle click still toggling do-not-disturb, its cross following it.
    pub(crate) fn bell_without_server(&mut self) {
        self.notify_view(NotifyView { unread: 0, dnd: self.dnd.on(), serving: false });
    }

    /// The server (`BusApp::notifications`, for a caller that already borrows other fields of `App`).
    pub(crate) fn notifications(&self) -> Option<&Notifications> {
        self.bus.notifications()
    }

    /// The bell's new view: repainted when the bar shows a change, one line per changed state.
    pub(crate) fn notify_view(&mut self, view: NotifyView) {
        let before = self.bar.notifications;
        // The bell's view never passes `on_bar_message`: the OSD's do-not-disturb pill reads it here.
        self.osd_hear(&Msg::Notifications(view));
        if self.bar.apply(Msg::Notifications(view)) {
            self.dirty = true;
        }
        for line in bell_lines(before, view) {
            log(line);
        }
        // The name was just acquired: an alert held back for want of a server goes out now.
        if view.serving && !before.is_some_and(|b| b.serving) {
            // A shutdown warning held back for want of a server goes out now, before its minute.
            self.shutdown_check_clock();
            self.failed_deliver(true);
            self.portal_feed(&Msg::Notifications(view));
            // An invalid bar.toml, said once: the name is never held at the start, so this is the
            // first moment it can be, and a later reacquisition finds it said.
            let out = self.config_errors.take_bar_notice(view.serving);
            self.map_config_errors(out);
            let out = self.config_errors.take_font_notice(view.serving);
            self.map_config_errors(out);
        }
    }

    /// A Shield notice, through the server only while it serves: app `alpheus`,
    /// normal urgency; under do-not-disturb it goes to the history like every notice.
    pub(crate) fn shield_notice(&mut self, kind: alpheus_shield::shield::NoticeKind) {
        let Some(sh) = self.shield.as_ref() else { return };
        if !self.notifications().is_some_and(|n| n.held()) {
            log("shield: no notification (not serving)");
            return;
        }
        let n = alpheus_shield::shield::incoming(&kind, &sh.config);
        self.bus.post(n, Posting::PLAIN);
    }

    /// Clear all: every notification goes (their NotificationClosed sent while the name is held).
    pub(crate) fn clear_notifications(&mut self) {
        self.notify_act(|n| n.act(Center::clear));
        log("notifications: cleared");
    }
}

/// Whether this daemon holds the notification name (`None`: no server): what a bubble given by
/// another feature needs to know before it is posted.
pub(crate) fn serving(server: Option<&Notifications>) -> bool {
    server.is_some_and(|n| n.held())
}

/// `alpheus-launch --dnd …` / `--clear-notifications` (`shell/socket/glue/mod.rs`,
/// `watch_connection`, the quick panel's row and the tools menu give it to the root's
/// `map_notify`). The leaf reads the configuration it is given: a refusal when the `notifications`
/// module is not in `modules`; `now` is the Unix time.
pub(crate) fn verb(request: &Request, config: &BarConfig, now: u64) -> Out {
    if !config.modules.contains(&ModuleId::Notifications) {
        return Out::Reply(Reply::Error("the notifications module is not in modules".into()));
    }
    match request {
        Request::Dnd(verb) => Out::Dnd(*verb, None),
        Request::DndOn(end) => match dnd_end_unix(*end, now) {
            Ok(t) => Out::Dnd(DndVerb::On, Some(t)),
            Err(msg) => Out::Reply(Reply::Error(msg)),
        },
        Request::ClearNotifications => Out::Clear,
        Request::Toggle
        | Request::Close
        | Request::Calc
        | Request::Windows
        | Request::Dmenu { .. }
        | Request::FailedRefresh
        | Request::Osd(_)
        | Request::OsdShow(_)
        | Request::Custom(_)
        | Request::Bar(_)
        | Request::Quick(_)
        | Request::Popup(_)
        | Request::Timer(_)
        | Request::Notes
        | Request::NotesAppend(_)
        | Request::Clipboard
        | Request::ClipboardClear
        | Request::Tools
        | Request::Binds
        | Request::Kill
        | Request::Power
        | Request::Outputs
        | Request::OutputsTry(_)
        | Request::OutputsKeep
        | Request::OutputsRevert
        | Request::Shield(_)
        | Request::Capture(_)
        | Request::Wallpaper(_)
        | Request::Center(_)
        | Request::Battery
        | Request::BatteryAsk(_)
        | Request::NightLight
        | Request::NightLightSet(_)
        | Request::ShieldDevices
        | Request::ShieldAllowId(_)
        | Request::PortalLogin
        | Request::Settings(_) => Out::Reply(Reply::Done),
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the pure helpers of `app.rs`: the bell's log lines. No clock and no daemon.
    use super::*;

    /// A configuration with the `notifications` module listed or not.
    fn listed(on: bool) -> BarConfig {
        let mut config = BarConfig::default();
        config.modules.retain(|m| *m != ModuleId::Notifications);
        if on {
            config.modules.push(ModuleId::Notifications);
        }
        config
    }

    #[test]
    fn a_verb_names_what_the_root_does() {
        use alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd;
        assert_eq!(verb(&Request::Dnd(DndVerb::Toggle), &listed(true), 1000), Out::Dnd(DndVerb::Toggle, None));
        assert_eq!(verb(&Request::DndOn(DndEnd::For(60)), &listed(true), 1000), Out::Dnd(DndVerb::On, Some(1060)));
        assert!(matches!(verb(&Request::DndOn(DndEnd::For(0)), &listed(true), 1000), Out::Reply(Reply::Error(_))), "a bad end is refused");
        assert_eq!(verb(&Request::ClearNotifications, &listed(true), 1000), Out::Clear);
        assert_eq!(verb(&Request::Toggle, &listed(true), 1000), Out::Reply(Reply::Done), "not a verb of this module");
        assert!(matches!(verb(&Request::Dnd(DndVerb::Off), &listed(false), 1000), Out::Reply(Reply::Error(_))), "without the module");
        assert!(matches!(verb(&Request::ClearNotifications, &listed(false), 1000), Out::Reply(Reply::Error(_))), "Clear all too");
    }

    #[test]
    fn the_bell_logs_only_what_changed() {
        let v = |serving, dnd| NotifyView { unread: 0, dnd, serving };
        assert_eq!(bell_lines(None, v(false, false)), ["bell: not serving", "bell: dnd off"], "the first view says both");
        assert_eq!(bell_lines(Some(v(false, false)), v(true, false)), ["bell: serving"]);
        assert_eq!(bell_lines(Some(v(true, false)), v(true, true)), ["bell: dnd on"]);
        assert_eq!(bell_lines(Some(v(true, true)), v(false, false)), ["bell: not serving", "bell: dnd off"]);
        assert!(bell_lines(Some(v(true, true)), NotifyView { unread: 3, ..v(true, true) }).is_empty(), "the count alone is no news");
    }
}
