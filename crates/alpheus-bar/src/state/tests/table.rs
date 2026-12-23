//! The facts `ModuleId` holds for the config tree (`config/module.rs`) agree with the table.

use super::super::modules::row::ModuleRow as _;
use super::super::modules::table::MODULES;
use alpheus_config::bar::module_id::ModuleId;

#[test]
fn all_follows_the_table_row_by_row() {
    for (i, spec) in MODULES.iter().enumerate() {
        assert_eq!(ModuleId::ALL[i], spec.id, "row {i}");
    }
}

#[test]
fn the_facts_of_a_module_are_the_ones_of_its_row() {
    for m in ModuleId::ALL {
        let spec = m.spec();
        assert_eq!(m.name(), spec.name, "{m:?}");
        assert_eq!(m.has_tab(), spec.tab.is_some(), "{m:?}");
        assert_eq!(m.has_popup(), spec.popup.is_some(), "{m:?}");
        assert_eq!(m.popup_needs_quick(), spec.popup_needs_quick, "{m:?}");
    }
}
