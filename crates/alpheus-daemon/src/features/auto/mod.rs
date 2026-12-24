//! The automatic behaviours of the desktop: one pure machine per behaviour (`alpheus-shield`, `auto/`), and the glue
//! that carries out what a machine orders (`app/`) and holds the gamma controls (`gamma/`).

use alpheus_shield::auto as model;
use model::night;

mod app;
mod gamma;
pub(crate) use app::{
    Ask, AutoApp, carry_out,
    night::{auto_changed, night_request, night_tick, night_toggle_now, request::night_row_now},
};
