//! The Displays tab's state and logic: profiles, outputs, their settings panel and the trial.
//! That is the profile bar, switching an output on or off, the settings
//! panel of an output, saving the current layout as a profile, and the "Keep these settings?" trial.
//!
//! The alpheus daemon owns everything that touches the screens: it speaks the Wayland output
//! protocol, holds the 15-second trial and rolls it back by itself. This tab only asks. It sends a
//! plan with `Op::TryDisplays`, shows a countdown from its own clock (brought forward by the
//! daemon's "seconds left"), sends `Op::KeepDisplays` or `Op::RevertDisplays`, and learns from its
//! 2-second read how a trial ended. The geometry (`alpheus_ipc::displays::geometry`: placements, the
//! solver) and the profiles file (`alpheus_ipc::displays::profiles`) are shared model code; this file
//! holds the tab's state, and `save.rs`, `trial_flow.rs` and `settings_panel/` turn what the user
//! does into a `Plan` with them.
//!
//! Never:
//! - talk to the compositor or run a tool: every request leaves through `send_op` and the worker
//!   talks to the daemon's socket;
//! - plan on outputs that may be stale: while a configuration is in flight, or a read has not come
//!   after an answer (`awaiting_read`), a change is refused with a message;
//! - overwrite a `displays.toml` that could not be read (`profiles_invalid`);
//! - draw anything: `views/displays/` draws the tab from this state.
//!
//! See: docs/features/displays.md,
//! docs/decisions.md ("The displays are changed by the daemon, and its trial lives there"),
//! docs/features/control-center.md.

use crate::app::center::App;
use crate::app::center::tabs::displays::trial::Trial;
use crate::state::item::Item;
use alpheus_ipc::displays::profiles::Profile;
use alpheus_ipc::displays::wire::trial_end::TrialEnd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

mod follow;
pub mod keep;
mod night;
mod outputs;
mod panel;
mod placement;
mod profile_bar;
mod save;
mod save_dialog;
mod settings_panel;
pub mod trial;
mod trial_flow;
pub use night::night_text;
pub(in crate::app) use night::{night_adjust, night_done};
pub use panel::Panel;
pub use placement::{panel_fields, place_label, placement_labels};
pub use save_dialog::SaveDialog;
pub use settings_panel::panel_field::PanelField;
pub use settings_panel::place_choice::PlaceChoice;

/// Delay before the daemon rolls back to the previous settings.
pub const KEEP_DELAY: Duration = Duration::from_secs(15);

/// How long a profile picked from the palette waits for the tab to unlock: one watchdog and a
/// refresh. Past that it is dropped, never applied unasked much later.
pub const QUEUED_PROFILE_WAIT: Duration = Duration::from_secs(10);

/// The tab's state outside the outputs it reads (those are in `App::data.displays`).
#[derive(Debug, Default)]
pub struct DisplaysTab {
    pub profiles: Vec<Profile>,
    /// displays.toml; `None`: saving is impossible (tests).
    pub profiles_path: Option<PathBuf>,
    /// The file loaded at startup was invalid (warning kept): saving would
    /// overwrite it without having been able to read it, refused until the
    /// user has fixed it (set by `build_app`).
    pub profiles_invalid: bool,
    /// Chip selected in the profile bar; `profiles.len()` designates
    /// "+ Save current".
    pub profile_sel: usize,
    pub trial: Option<Trial>,
    /// This tab has tried a change: the daemon's reports of how a trial ended are told (after
    /// Cancel or the countdown, the box is already closed).
    pub following: bool,
    /// The end last told (Keep, or a report): the same end reported again is not told twice, a
    /// different one is (a revert the compositor refused). None once the daemon reports no trial.
    pub told: Option<TrialEnd>,
    /// Profile requested from the palette: applied on the next read that unlocks the tab.
    pub queued_profile: Option<String>,
    /// When the queued profile is dropped (`QUEUED_PROFILE_WAIT` after it was asked).
    pub queued_until: Option<Instant>,
    /// A plan has answered and no fresh read has arrived yet, or the last read said the daemon
    /// is busy or reported an end: the known outputs may be those of a rejected trial, so
    /// nothing is planned on top of them until a read with no trial (or this tab's own open one).
    pub awaiting_read: bool,
    /// What the daemon said to the last night light choice it refused: shown in that row only.
    pub night_note: Option<String>,
}

/// The focusable items of the Displays tab: the profile bar, one row per output, then the night
/// light's row when the daemon has one.
pub(in crate::app) fn items(app: &App) -> Vec<Item> {
    let outputs = app.outputs().iter().map(|o| Item::Output(o.name.clone()));
    std::iter::once(Item::DisplayProfiles).chain(outputs).chain(night::present(app).then_some(Item::NightLight)).collect()
}

#[cfg(test)]
pub(crate) mod tests;
