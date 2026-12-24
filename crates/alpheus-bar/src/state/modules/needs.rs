//! `NeedsOf`, what the configured modules ask for together, and the OSD's kinds.
//!
//! What they ask for is the sum of their rows' `Needs`.

use crate::state::modules::row::ModuleRow as _;
use alpheus_config::{bar::module_id::ModuleId, bar::needs::Needs, notify::osd_config::OsdConfig};

/// `Needs::of`: the needs are the config tree's type, which knows no module's row, so the sum over
/// `MODULES` is this trait's.
pub trait NeedsOf {
    /// What `modules` ask for together.
    fn of(modules: &[ModuleId]) -> Needs;
}

impl NeedsOf for Needs {
    fn of(modules: &[ModuleId]) -> Needs {
        modules.iter().fold(Needs::NONE, |n, m| n.or(m.spec().needs))
    }
}

/// What `modules` ask for, with the OSD's kinds when `osd` is among them: each kind brings the source
/// it reads (`OsdKind::needs`), and kinds without the module bring nothing. See docs/decisions.md,
/// "An OSD kind is opt-in and brings the source it reads".
pub fn needs_of(modules: &[ModuleId], osd: &OsdConfig) -> Needs {
    let needs = Needs::of(modules);
    if !modules.contains(&ModuleId::Osd) {
        return needs;
    }
    osd.kinds.iter().fold(needs, |n, k| n.or(k.needs()))
}
