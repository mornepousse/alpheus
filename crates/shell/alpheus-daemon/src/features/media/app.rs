//! The media module's wiring: the bar's view, the popup's opening, its actions, and its 1 s tick.
//!
//! Never:
//! - arm the tick for a closed popup, or when the player is paused or at the end of its track:
//!   nothing runs at rest;
//! - wait for D-Bus traffic to show a pin: a pin sends none, so `media_pin` takes the bar's new view
//!   itself.
//!
//! See: docs/features/media.md, and
//! docs/decisions.md ("The media popup computes the position, and reads it only while open").

use crate::features::media::{self};
use crate::shell::host::ask::OpenAsk;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_session_bus::follow::mpris::Mpris;
use alpheus_status::media::popup::media_action::MediaAction;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;
use std::time::Instant;

impl App {
    /// The media module's view from either connection. The bars repaint only when what they show
    /// changes (`Bar::apply`), and one line marks the module appearing or going.
    pub(crate) fn media_view(&mut self, view: Option<MediaView>) {
        let (before, after) = (self.bar.media.is_some(), view.is_some());
        // The view never passes `on_bar_message`: the OSD's track pill reads it here.
        let m = Msg::Media(view);
        self.osd_hear(&m);
        if self.bar.apply(m) {
            self.dirty = true;
        }
        if before != after {
            log(if after { "media: shown" } else { "media: hidden" });
        }
    }

    /// Left press on the media module: toggles its popup under it (a second click closes it).
    #[cold]
    pub(crate) fn media_toggle(&mut self, anchor: PopupAnchor) {
        if self.popup.media_shown() {
            self.popup_close(PopupClose::OutsideClick);
            return;
        }
        let now = Instant::now();
        // Nothing opens without a player that is shown: no connection, or every player stopped.
        // The bar shows the module only for a shown player, so this guard is reached only by a race
        // (the player stops between the draw and the click); no test covers it, and without it an
        // empty framed popup would open.
        let Some(mpris) = self.bus.media() else { return };
        let players = Mpris::players(mpris);
        let Some(rows) = self.media.open(players, now) else { return };
        self.popup.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Media, Input::Grab, rows));
    }

    /// Carries out what a key or a press asked of the popup.
    pub(crate) fn media_action(&mut self, action: MediaAction) {
        match action {
            MediaAction::Nothing => {}
            MediaAction::Redraw => self.media_popup_refresh(),
            MediaAction::Close => self.popup_close(PopupClose::Escape),
            // The player answers with PropertiesChanged, which repaints; the refresh shows the
            // selection the press moved.
            MediaAction::Control(c) => {
                self.mpris_do(|m, out| m.control(out, c));
                self.media_popup_refresh();
            }
            MediaAction::Seek(offset) => {
                self.mpris_do(|m, out| m.seek(out, offset));
                self.media_popup_refresh();
            }
            MediaAction::SeekTo(target) => {
                self.media_seek_to(target);
                self.media_popup_refresh();
            }
            MediaAction::Pin(name) => {
                self.media_pin(&name);
                self.media_popup_refresh();
            }
        }
    }

    /// Seeks the active player to an absolute position (`Seek(target - current)`), when `CanSeek`
    /// is true and the current position is known.
    pub(crate) fn media_seek_to(&mut self, target_us: u64) {
        let now = Instant::now();
        self.mpris_do(|m, out| {
            if let Some(offset) = m.players().active().and_then(|p| alpheus_status::media::popup::seek_offset_to(p, target_us, now)) {
                m.seek(out, offset);
            }
        });
    }

    /// Pins `name` (the media popup's or the panel's card). A pin changes the active player with no
    /// D-Bus traffic to carry the bar's view: it is taken here, at once (the one place it changes
    /// outside an output).
    pub(crate) fn media_pin(&mut self, name: &str) {
        let mut change = None;
        self.mpris_do(|m, out| {
            m.pin(name);
            m.resync_active(out);
            change = m.take_view_change();
        });
        if let Some(view) = change {
            self.media_view(view);
        }
    }

    /// After anything that may change what the popup shows (a host's output, a tick, a key): the
    /// rows rebuilt and painted (`Popups::draw` commits nothing when they did not change), the tick
    /// re-synced. The bar's view is not rebuilt here (once a tick, per output): the outputs carry
    /// it (`take_view_change`), and the pin takes it itself.
    ///
    /// No player shown any more, or no host: the popup closes (player gone). Popup closed: only
    /// the timer is synced (to none).
    pub(crate) fn media_popup_refresh(&mut self) {
        if !self.popup.media_shown() {
            self.media_timer_sync();
            return;
        }
        let rows = self.media.rows(self.bus.media().map(|m| m.players()), Instant::now());
        let Some(rows) = rows else {
            self.popup_close(PopupClose::PlayerGone);
            return;
        };
        self.popup_paint(rows);
        self.media_timer_sync();
    }

    /// The tick follows `media::popup::player_tick`: armed only while the popup is open (or the panel
    /// showing its card) and the active player plays, its position known, before the end of its
    /// track; removed otherwise. An armed tick still ahead is kept (`next_deadline`).
    pub(crate) fn media_timer_sync(&mut self) {
        let now = Instant::now();
        let open = self.popup.media_shown() || self.popup.panel().is_some();
        // How long until the next redraw, if one is due: needs a connection, an active player and
        // a position it knows.
        let mut due = None;
        if let Some(mpris) = self.bus.media()
            && let Some(player) = mpris.players().active()
        {
            due = media::popup::player_tick(open, player, now);
        }
        self.media.sync_tick(self.loop_handle.as_ref(), due, now, App::media_tick);
    }

    /// The tick fired (calloop callback; its source is dropped).
    pub(crate) fn media_tick(app: &mut App, _: Instant) {
        app.media.fired();
        app.media_popup_refresh();
        app.panel_refresh();
    }

    /// The media popup or the panel (its card follows the same Seeked rule and tick) went, whatever
    /// closed it (`popup_close`): the Seeked rule goes and the tick with it — `media_timer_sync` sees
    /// no popup now.
    pub(crate) fn media_closed(&mut self) {
        self.media.closed();
        self.mpris_do(|m, out| m.popup_closed(out));
        self.media_timer_sync();
    }
}
