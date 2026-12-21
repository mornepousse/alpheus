//! The notifications module on the daemon's state: the server's start, the bell, Clear all, the battery and failed-units notices, and the `alpheus-launch` verbs.
//!
//! Never:
//! - start a thread or run a command (a guardrail, `the_tray_spawns_no_thread`, covers this file);
//! - treat an alert or a notice as given while the server does not hold the name: `failed_deliver`
//!   and the battery's `battery_deliver` (`features/battery/app/mod.rs`) pass `serving`, and what is held
//!   back is offered again when the server starts serving;
//! - panic (a guardrail, `the_notification_server_has_no_panicking_path`, covers this file).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("A battery alert is given only while the server serves").

use crate::config::ModuleId;
use crate::features::dnd::dnd_end_unix;
use crate::features::notify::{Center, NotifyView};
use crate::features::tray::notifications_of;
use crate::link::{Host, LinkOutput, LinkUser, host};
use crate::log::write as log;
use crate::session_bus::notifications::{Notifications, minute_now};
use crate::session_bus::router::TrayOutput;
use crate::state::Msg;
use crate::wayland::App;
use alpheus_common::launcher_ipc::{DndVerb, Reply, Request};
use std::time::Instant;

/// The wall clock in Unix seconds; 0 if the clock reads before 1970 (the only way `duration_since`
/// fails).
pub(crate) fn unix_now() -> u64 {
    alpheus_common::local_time::unix_secs()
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
    /// The notifications server, once, at startup (`wanted`: in `modules`). It goes on the tray's
    /// connection when the tray runs; otherwise on the bar's link, opened here or joined. Without the
    /// module: nothing, no RequestName.
    pub(crate) fn start_notifications(&mut self, wanted: bool) {
        match host(wanted, self.buses()) {
            Host::Nothing => {}
            Host::NoBus => {
                log("notifications: no session bus");
                self.bell_without_server();
            }
            Host::OnTray => {
                if let Some(tray) = self.tray.conn_mut() {
                    tray.start_notifications(&self.bar.config.notifications, self.dnd.on());
                }
                log("notifications: on the tray's session bus");
                // Its RequestName is pending (the tray's deadline timer), its first view deferred.
                self.tray_output(TrayOutput::default());
            }
            Host::OnLink | Host::OwnBus => {
                if self.link.session.is_none() && !self.open_link(LinkUser::Notifications) {
                    self.bell_without_server();
                    return;
                }
                if let Some(link) = self.link.session.as_mut() {
                    link.start_notifications(&self.bar.config.notifications, self.dnd.on());
                }
                log("notifications: on the bar's session bus");
                // Its first view waits in the link (`has_ready`): `link_sync` routes it from an idle.
                self.link_output(LinkOutput::default());
            }
        }
    }

    /// In `modules` with no server (no session bus, or its link failed): the bell is drawn muted
    /// ("not serving"), its middle click still toggling do-not-disturb, its cross following it.
    pub(crate) fn bell_without_server(&mut self) {
        self.notify_view(NotifyView { unread: 0, dnd: self.dnd.on(), serving: false });
    }

    /// The server, wherever it lives (`notifications_of` is a free function of the two places, so a
    /// caller that already borrows other fields of `App` can call it too).
    pub(crate) fn notifications(&self) -> Option<&Notifications> {
        notifications_of(self.tray.conn(), self.link.session.as_ref())
    }

    /// The bell's new view: repainted when the bar shows a change, one line per changed state.
    pub(crate) fn notify_view(&mut self, view: NotifyView) {
        let before = self.bar.notifications;
        // The bell's view never passes `on_bar_message`: the OSD's do-not-disturb pill reads it here.
        self.osd_passive(&Msg::Notifications(view));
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
            self.battery_deliver(None);
            self.failed_deliver(true);
            self.portal_feed(&Msg::Notifications(view));
            // An invalid bar.toml, said once: the name is never held at the start, so this is the
            // first moment it can be, and a later reacquisition finds it said.
            if let Some(n) = self.config_errors.take_bar_notice(view.serving) {
                self.notify_act(move |s| {
                    s.act(|c| {
                        c.notify(n, Instant::now(), minute_now());
                        c.take_effects()
                    });
                });
            }
        }
    }

    /// Feeds the failed-units notice the bar's total (`again`: the server just started, so the last
    /// total seen once more; else the total changed, `Msg::Units` or the user manager's): a notice
    /// when `[failed] notify` is on and the total rose above the last one notified. Counts as given
    /// only while this daemon holds the name; before that it stays armed.
    pub(crate) fn failed_deliver(&mut self, again: bool) {
        let serving = self.notifications().is_some_and(|n| n.held());
        let Some(notice) = self.failed_notice.as_mut() else { return };
        let total = if again { notice.last() } else { crate::features::failed::total(&self.bar.failed) };
        let Some(n) = notice.feed(total, serving) else { return };
        let incoming = crate::features::failed::incoming(n);
        self.notify_act(move |s| {
            s.act(|c| {
                c.notify(incoming, Instant::now(), minute_now());
                c.take_effects()
            });
        });
        log("failed: notice");
    }

    /// A Shield notice, through the server only while it serves: app `alpheus`,
    /// normal urgency; under do-not-disturb it goes to the history like every notice.
    pub(crate) fn shield_notice(&mut self, kind: crate::features::shield::NoticeKind) {
        let Some(sh) = self.shield.as_ref() else { return };
        if !self.notifications().is_some_and(|n| n.held()) {
            log("shield: no notification (not serving)");
            return;
        }
        let n = crate::features::shield::app::incoming(&kind, &sh.config);
        self.notify_act(move |s| {
            s.act(|c| {
                c.notify(n, Instant::now(), minute_now());
                c.take_effects()
            });
        });
    }

    /// Clear all: every notification goes (their NotificationClosed sent while the name is held).
    pub(crate) fn clear_notifications(&mut self) {
        self.notify_act(|n| n.act(Center::clear));
        log("notifications: cleared");
    }

    /// `alpheus-launch --dnd …` / `--clear-notifications`, answered before the launcher's guard
    /// (`shell/socket/glue/mod.rs`, `watch_connection`). Done, even with no session bus (the file is still written); an error when the
    /// module is not in `modules`.
    pub(crate) fn notifications_verb(&mut self, request: &Request) -> Reply {
        if !self.bar.config.modules.contains(&ModuleId::Notifications) {
            return Reply::Error("the notifications module is not in modules".into());
        }
        match request {
            Request::Dnd(verb) => self.dnd_apply(self.dnd.model().after_verb(*verb, None), ""),
            Request::DndOn(end) => match dnd_end_unix(*end, unix_now()) {
                Ok(t) => self.dnd_apply(self.dnd.model().after_verb(DndVerb::On, Some(t)), ""),
                Err(msg) => return Reply::Error(msg),
            },
            Request::ClearNotifications => self.clear_notifications(),
            Request::Toggle
            | Request::Close
            | Request::Calc
            | Request::Windows
            | Request::Dmenu { .. }
            | Request::FailedRefresh
            | Request::Osd(_)
            | Request::Quick(_)
            | Request::Popup(_)
            | Request::Timer(_)
            | Request::Notes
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
            | Request::Read(_)
            | Request::Dictate(_)
            | Request::Center(_)
            | Request::Battery
            | Request::BatteryAsk(_)
            | Request::NightLight
            | Request::NightLightSet(_)
            | Request::ShieldDevices
            | Request::ShieldAllowId(_)
            | Request::VoiceSettings
            | Request::VoiceSet(_)
            | Request::PortalLogin
            | Request::Settings(_) => {}
        }
        Reply::Done
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the pure helpers of `app.rs`: the bell's log lines. No clock and no daemon.
    use super::*;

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
