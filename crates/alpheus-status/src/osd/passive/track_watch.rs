//! `TrackWatch`, the trigger memory of the track that plays.

use crate::osd::watch::GRACE;
use alpheus_vocab::media::media_view::MediaView;
use std::time::Instant;

/// The track's trigger memory. Unlike `Passive`, the title is learnt whatever the player says,
/// but a new one shows only while it plays: a track skipped while paused, then resumed, shows
/// nothing, and so does a pause and resume of the same track. The first view after no player is
/// the baseline, and a `GRACE` follows it (a player that appears sends its metadata in bursts).
#[derive(Debug, Clone, Default)]
pub struct TrackWatch {
    last_title: Option<String>,
    grace: Option<Instant>,
}

impl TrackWatch {
    /// The active player's view at `now` (None: no player); Some: the title to show.
    pub fn hear(&mut self, view: Option<&MediaView>, now: Instant) -> Option<String> {
        let Some(view) = view else {
            self.last_title = None;
            self.grace = None;
            return None;
        };
        // An unchanged title (most views: a pause, a resume, a position) allocates nothing.
        let old = match self.last_title.as_deref() {
            Some(old) if old == view.title => return None,
            old => old.is_some(),
        };
        self.last_title = Some(view.title.clone());
        if !old {
            self.grace = Some(now + GRACE);
            return None;
        }
        // Inside the grace: before its end (at exactly its end it is over).
        let inside = self.grace.is_some_and(|end| now < end);
        if view.playing && !inside { Some(view.title.clone()) } else { None }
    }
}
