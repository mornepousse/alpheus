//! `ViewFn`, how the players become the bar's view: the media feature's function, given at wiring.

use alpheus_sources::session::players::Players;
use alpheus_vocab::media::media_view::MediaView;

/// Builds the bar's view of the players (`title_max` columns at most): the media feature's, given
/// by whoever starts the consumer, so the bus decides nothing about what is shown.
pub type ViewFn = fn(&Players, u16) -> Option<MediaView>;

/// No builder given: no view. Under `cfg(test)` the media feature's own, so the base tests of this
/// file keep reading the view they were written against (the mover gives them `with_view`).
pub(super) fn no_view(_: &Players, _: u16) -> Option<MediaView> {
    None
}
