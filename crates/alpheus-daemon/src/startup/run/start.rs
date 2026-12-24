//! What `run` starts once the loop exists: the modules that live on it, then the threads that feed it.

use super::Plan;
use crate::sources;
use crate::startup::feed::messages;
use crate::startup::mail::Mail;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_common::exec::executor::Executor;
use alpheus_common::paths;
use alpheus_sources_dbus::wire::domain::Domain;
use smithay_client_toolkit::reexports::calloop::{LoopHandle, channel};
use std::sync::Arc;

/// The modules that live on the loop: the theme watch, the camera watch, the tray, media,
/// notifications, the mode file and the portal; the theme is resolved once more last. The order
/// matters (see the comments, and the guardrail on the startup theme).
pub(super) fn start_modules(state: &mut App, handle: &LoopHandle<'static, App>, plan: &Plan) {
    let want = &plan.want;
    // Hot reload of the theme: one inotify fd, no thread, no timer.
    crate::watch::app::start(state, handle);
    // The camera devices: an inotify fd and one scan, only with `privacy`.
    if plan.privacy {
        crate::features::privacy::camera_app::start(state, handle, &plan.camera_roots.0, &plan.camera_roots.1);
    }
    // The tray, the first client of the one session bus; the others join it.
    state.start_tray(want.tray);
    // The media module, on the session bus, which the portal joins next.
    state.start_media(want.media);
    // The user manager's failed-units count, on the same connection.
    if want.failed && state.bar.config.failed.user_units {
        state.start_failed(true);
    } else {
        state.failed_user_never();
    }
    // The notifications server: do-not-disturb as it was left, then the name requested on
    // the session bus (shared with the media module and the portal).
    if want.notifications {
        let out = state.dnd.load(alpheus_common::local_time::unix_secs());
        state.map_dnd(out);
    }
    // The focus timer as it was left (nothing without `timer` in `modules`): its chip, even idle,
    // and its deadline; with the loop handle made, whatever `notifications` is.
    state.timer_load(crate::features::timer::app::unix_ms());
    state.start_notifications(want.notifications);
    // A capture's private file left by a daemon that was killed mid-copy.
    alpheus_captures::output::remove_stale(&paths::runtime_dir().join("alpheus"));
    // The mode file for the TUI: $XDG_RUNTIME_DIR/alpheus/mode, nothing when unset.
    state.theme.mode_runtime = alpheus_common::theme::mode_file::runtime_from(|k| std::env::var_os(k));
    // mode = "auto": the portal on the session bus (shared with the media
    // module) when the tray is off. Never a second connection, never a retry.
    state.follow_portal_if_auto();
    // Written now, once the mode is known: dark until the portal answers (then rewritten).
    state.publish_mode();
    // One more resolve, last: a file matugen wrote between the first read and the watch being
    // armed (or half-written at the first read) is picked up now, and from here on the watch sees
    // everything. After `start_tray` and `follow_portal_if_auto`, never before: earlier, the
    // portal start would see no bus and give up for the whole session. Idempotent: no repaint when
    // the roles are equal, warnings deduplicated.
    state.theme_changed();
}

/// The threads that feed the loop: compositor, sound and D-Bus, each only when wanted.
pub(super) fn start_sources(state: &mut App, tx: &channel::Sender<Mail>, plan: &Plan, exec: &Arc<dyn Executor>) {
    let want = &plan.want;
    let tx_compositor = tx.clone();
    sources::compositor::start(alpheus_common::process::compositor::detect(|k| std::env::var_os(k)), plan.keyboard, move |e| {
        tx_compositor.send(Mail::Bar(Msg::Compositor(e))).is_ok()
    });
    if want.sound {
        let tx = tx.clone();
        // Shared with the quick panel: the loop keeps a clone (`App::quick.sound_tap`).
        let tap = Arc::new(alpheus_sources::sound::pipewire::tap::SoundTap::new(plan.privacy));
        state.quick.sound_tap = Some(tap.clone());
        alpheus_sources::sound::session::start(exec.clone(), plan.scope, tap, move |s| tx.send(Mail::Bar(Msg::Sound(s))).is_ok());
    }
    if !want.dbus.is_empty() {
        let tx = tx.clone();
        // The quick panel's Wi-Fi: the loop asks the D-Bus thread through this tap, two fds at rest, no thread, no timer (the panel and the network domain only).
        if state.quick_enabled() && want.dbus.contains(&Domain::Network) {
            match alpheus_sources_dbus::nm::wifi::wifi_tap::WifiTap::new() {
                Ok(t) => state.quick.wifi_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("quick: no Wi-Fi tap ({word})", word = alpheus_base::log::error_word(&e))),
            }
            // The VPN row and detail: read on the network domain, with the Wi-Fi's.
            match alpheus_sources_dbus::nm::vpn::vpn_tap::VpnTap::new() {
                Ok(t) => state.quick.vpn_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("quick: no VPN tap ({word})", word = alpheus_base::log::error_word(&e))),
            }
        }
        // The Bluetooth row and detail, the same way as the Wi-Fi tap above.
        if state.quick_enabled() && want.dbus.contains(&Domain::Bluetooth) {
            match alpheus_sources_dbus::bluetooth::bt_tap::BtTap::new() {
                Ok(t) => state.quick.bt_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("quick: no Bluetooth tap ({word})", word = alpheus_base::log::error_word(&e))),
            }
        }
        // The battery detail's button: the keeper's tap, only with `charge_limit = true` and the panel.
        state.battery.make_tap(state.bar.config.battery.charge_limit, state.quick_enabled());
        // The failed-units count's word (`failed-refresh`), only with its domain.
        if want.dbus.contains(&Domain::Units) {
            match alpheus_sources_dbus::session::taps::units_tap::UnitsTap::new() {
                Ok(t) => state.units_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("failed: no units tap ({word})", word = alpheus_base::log::error_word(&e))),
            }
        }
        let tx_read = tx.clone();
        alpheus_sources_dbus::session::start::start(
            want.dbus.clone(),
            state.quick.wifi_tap.clone(),
            state.quick.bt_tap.clone(),
            state.quick.vpn_tap.clone(),
            state.units_tap.clone(),
            alpheus_sources_dbus::session::session_options::SessionOptions::of(&state.bar.config),
            state.bar.config.battery.charge_limit,
            state.battery.tap(),
            move |s| messages(s).into_iter().all(|m| tx.send(Mail::Bar(m)).is_ok()),
            move || tx_read.send(Mail::Bar(Msg::UnitsRead)).is_ok(),
        );
    }
}
