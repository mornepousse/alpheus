//! `SourcePlan`, what one open reads after its apps, and the real run of it.

use crate::sources::capture;
use crate::sources::entries::Entries;
use alpheus_base::log::write as log;
use alpheus_common::exec::executor::Executor;
use alpheus_config::launcher::source_config::SourceConfig;
use std::sync::Arc;

/// What one open reads after its apps: its configured sources, and the
/// executor that runs their `list` (the daemon's own).
pub struct SourcePlan {
    pub sources: Vec<SourceConfig>,
    pub exec: Arc<dyn Executor>,
}

/// The real source run: each source in turn (`sources::capture::read_all`), its failures logged.
pub(super) fn read_plan(plan: &SourcePlan) -> Entries {
    capture::read_all(&plan.sources, plan.exec.as_ref(), &mut |m| log(m))
}
