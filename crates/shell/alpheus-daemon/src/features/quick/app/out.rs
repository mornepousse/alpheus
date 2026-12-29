//! What an entry of the panel asks of the other features: a small `Out` the root maps once.
//!
//! The root maps it in `map_quick` (`startup/route/outs.rs`), so the panel never reaches into
//! Shield or do-not-disturb. One ask per entry.
//!
//! Never: name Shield's or do-not-disturb's object here; say what is wanted, the root asks.
//!
//! See: docs/ARCHITECTURE.md ("Leaves"), docs/decisions.md ("Asks between features travel as an `Out`").

use super::open::Open;
use alpheus_vocab::shield::shield_ask::ShieldAsk;
use alpheus_vocab::shield::shield_view::ShieldView;

/// The ask of one entry. `Nothing` at rest.
#[must_use]
#[derive(Debug, Default, PartialEq)]
pub(crate) enum Out {
    #[default]
    Nothing,
    /// A panel is to open: Shield's view is made fresh first (`watched`: its flag is watched;
    /// `panel_open`: a panel is up), then the open's second half runs (`App::quick_open`).
    Open { watched: bool, panel_open: bool, open: Open },
    /// The Shield row's ask, made on this view; the root repaints when it did not move the view.
    Shield(ShieldAsk, Option<ShieldView>),
    /// The panel's `failed` on the Shield row ended.
    FailedDue,
    /// The blocked devices' listing goes.
    Forget,
    /// The do-not-disturb row was used.
    ToggleDnd,
    /// The open panel is repainted, for whoever changed what it shows.
    Refresh,
    /// The shown panel wants a read of the blocked devices: Shield is asked for it.
    ReadWanted,
}

impl Out {
    /// What follows a Shield row's ask, made on the view `before`, once Shield answered and the
    /// view is `now` (the repaint of a view that moved is Shield's own `Publish`): the panel is
    /// repainted when the ask did not move the view.
    pub(crate) fn after_shield(before: Option<ShieldView>, now: Option<ShieldView>) -> Out {
        if before == now { Out::Refresh } else { Out::Nothing }
    }
}
