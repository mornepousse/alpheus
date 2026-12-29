//! `MediaApp`, the media module as a leaf: the popup's state and its redraw tick.
//!
//! The tick is one timer, armed only while the popup is open (or the panel shows its card) and the
//! active player plays, up to the track's end. A key or a press answers a `MediaAction`; the
//! players are handed in, never read from the bus.
//!
//! Never: arm the tick at rest, or for a paused player (`sync_tick` takes `due` from
//! `popup::player_tick`, which says None for both); move an armed tick that is still ahead.
//!
//! See: docs/features/media.md, docs/decisions.md ("The media popup computes the position, and
//! reads it only while open")

use alpheus_bar::input::button::Button;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_sources::session::players::Players;
use alpheus_status::media::popup::media_action::MediaAction;
use alpheus_status::media::popup::{self, MediaPopup, next_deadline};
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_surface::keys::key::Key;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::{Duration, Instant};

/// The media module's state on the daemon: its tick.
pub(crate) struct MediaApp {
    /// The popup's selection, from the ask to the close: nothing while closed.
    popup: Option<MediaPopup>,
    tick: DeadlineTimer,
}

impl MediaApp {
    pub(crate) fn new() -> MediaApp {
        MediaApp { popup: None, tick: DeadlineTimer::new() }
    }

    /// The popup made for an open, and its first rows; None without a shown player (the module is
    /// shown only for one, so this is a race: the player stopped between the draw and the click).
    pub(crate) fn open(&mut self, players: &Players, now: Instant) -> Option<Boxed> {
        players.shown().next()?;
        let popup = MediaPopup::new(players);
        let rows = popup::rows(players, &popup, now, popup::WIDTH);
        self.popup = Some(popup);
        Some(rows)
    }

    /// ↑ ↓ ← →, Enter, Escape. Nothing without a popup or the players.
    pub(crate) fn key(&mut self, players: Option<&Players>, k: Key) -> MediaAction {
        match (self.popup.as_mut(), players) {
            (Some(p), Some(players)) => popup::key(p, players, k),
            _ => MediaAction::Nothing,
        }
    }

    /// A left press on a button or a player does what Enter does; the pointer over one selects it.
    pub(crate) fn pointer(&mut self, players: Option<&Players>, cell: Option<(u16, u16)>, kind: PopupPointer) -> MediaAction {
        let (Some(p), Some(players), Some(c)) = (self.popup.as_mut(), players, cell) else { return MediaAction::Nothing };
        match kind {
            PopupPointer::Press(Button::Left) => popup::press(p, players, c, popup::WIDTH),
            PopupPointer::Motion => popup::hover(p, players, c, popup::WIDTH),
            _ => MediaAction::Nothing,
        }
    }

    /// The popup's rows for the players as they are now (the selection follows them); None when
    /// no player is shown any more, or no popup is held: the popup is to close.
    pub(crate) fn rows(&mut self, players: Option<&Players>, now: Instant) -> Option<Boxed> {
        let (p, players) = (self.popup.as_mut()?, players?);
        players.shown().next()?;
        p.fit(players);
        Some(popup::rows(players, p, now, popup::WIDTH))
    }

    /// The popup went or was refused: its selection is dropped.
    pub(crate) fn closed(&mut self) {
        self.popup = None;
    }

    /// Arms the tick `due` from `now` (None: none is due, so the tick is removed); one armed and
    /// still ahead is kept.
    pub(crate) fn sync_tick<D: 'static>(
        &mut self,
        handle: Option<&LoopHandle<'static, D>>,
        due: Option<Duration>,
        now: Instant,
        fire: fn(&mut D, Instant),
    ) {
        self.tick.sync_opt(handle, next_deadline(due, self.tick.deadline(), now), fire);
    }

    /// Called first by the tick's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.tick.fired();
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the tick's life: armed while a redraw is due, removed otherwise, never at rest.
    use super::*;
    use smithay_client_toolkit::reexports::calloop::EventLoop;

    fn noop(_: &mut (), _: Instant) {}

    #[test]
    fn nothing_is_armed_at_rest() {
        assert!(!MediaApp::new().tick.is_armed());
    }

    #[test]
    fn an_armed_tick_still_ahead_is_kept_and_none_due_removes_it() {
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        let (mut m, now) = (MediaApp::new(), Instant::now());
        m.sync_tick(Some(&l.handle()), Some(Duration::from_secs(1)), now, noop);
        assert_eq!(m.tick.deadline(), Some(now + Duration::from_secs(1)));
        m.sync_tick(Some(&l.handle()), Some(Duration::from_secs(1)), now + Duration::from_millis(300), noop);
        assert_eq!(m.tick.deadline(), Some(now + Duration::from_secs(1)), "one still ahead is kept");
        m.sync_tick(Some(&l.handle()), None, now, noop);
        assert!(!m.tick.is_armed(), "paused or closed: nothing due, removed");
    }
}
