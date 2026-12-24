//! What the panel and the socket ask of the night light: its row, its body on the wire, the verb.

use crate::features::auto::app::AutoApp;
use crate::features::auto::app::night::epoch_now;
use crate::features::auto::night::NightRow;
use alpheus_common::wire::night::NightBody;
use alpheus_common::wire::night::state::NightState;

/// The native night light's row now; None without the gamma global.
pub(crate) fn night_row_now(auto: &AutoApp) -> Option<NightRow> {
    auto.night_row(epoch_now())
}

/// The body of the `night-light` reply: what the row says, `Off` without the gamma global.
pub(crate) fn night_body(auto: &AutoApp, epoch: i64) -> NightBody {
    auto.night_row(epoch).map_or(NightBody::Off, body_of)
}

pub(super) fn body_of(row: NightRow) -> NightBody {
    let (state, in_use) = match row {
        NightRow::Auto => (NightState::Auto, false),
        NightRow::OnUntil(m) => (NightState::OnUntil(m), false),
        NightRow::OffUntil(m) => (NightState::OffUntil(m), false),
        NightRow::InUse => (NightState::Auto, true),
    };
    NightBody::On { state, in_use }
}
