//! Energy: profile (powerprofilesctl) and "Keep awake", the toggle of bar.toml's `[quick]
//! keep_awake`.
//!
//! Keep awake is the user's own command and state, as the bar's row has them: the toggle runs as
//! given, and the state is read the way the daemon reads it (`toggle_state`: a file that exists, or
//! a process that runs). With no `toggle` configured the control center hides the tile and never
//! reads it; the `NotConfigured` error below stays as this backend's safety net.
//!
//! Never:
//! - name a program of ours for Keep awake: it is the user's (`[quick]`), never spelled in code;
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools).

pub mod power_profiles;
pub mod profiles;

use alpheus_common::backends::result::BResult;
use profiles::Profiles;

pub trait Energy: Send + Sync {
    fn profiles(&self) -> BResult<Profiles>;
    fn set_profile(&self, name: &str) -> BResult<()>;
    /// Keep awake's state; None when it cannot be told (no `state` configured, or unreadable).
    /// Not configured is an error whose text the tile shows.
    fn keep_awake(&self) -> BResult<Option<bool>>;
    /// Runs the configured toggle as given: its logic is the user's, not duplicated here.
    fn toggle_keep_awake(&self) -> BResult<()>;
    /// `[quick] night_light`'s state, by Keep awake's rules.
    fn night_light(&self) -> BResult<Option<bool>>;
    /// Runs `[quick] night_light`'s toggle as given.
    fn toggle_night_light(&self) -> BResult<()>;
}
