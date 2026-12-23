//! `ModuleRow`, the lookup of a module's row: `ModuleId::spec`.

use crate::state::modules::ModuleSpec;
use crate::state::modules::table::MODULES;
use alpheus_config::bar::module_id::ModuleId;

/// `ModuleId::spec`: the id is the config tree's type, the table is here, so the lookup is this
/// trait's.
pub trait ModuleRow {
    /// The module's row of `MODULES`.
    fn spec(self) -> &'static ModuleSpec;
}

impl ModuleRow for ModuleId {
    fn spec(self) -> &'static ModuleSpec {
        &MODULES[self as usize]
    }
}
