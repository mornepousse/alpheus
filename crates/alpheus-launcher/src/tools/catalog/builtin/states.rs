//! The states of the built-in toggles the daemon already knows.

use crate::tools::catalog::builtin::Builtin;
use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::table::BUILTINS;
use crate::tools::catalog::entry::Entry;
use crate::tools::catalog::entry_kind::EntryKind;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_config::panels::toggle::Toggle;
use alpheus_vocab::quick::night_row::NightRow;

/// Whether `b` is the night light entry and the native light is there: no command to prepare, the daemon toggles it.
pub fn drives_native_night(b: &Builtin, native: bool) -> bool {
    native && matches!(b.action, BuiltinAction::Toggle(Toggle::NightLight))
}

/// What the Tools entry answers for the native night light, from the row as it stood before the
/// toggle: "in use" while every gamma control is dead (nothing was done), nothing otherwise.
pub fn night_reply(row: Option<NightRow>) -> Option<Reply> {
    (row == Some(NightRow::InUse)).then(|| Reply::Error(NightRow::InUse.to_string()))
}

/// The state of the built-in entries among `entries` whose state the daemon knows itself, as
/// (position in `entries`, on): Do not disturb is `dnd`, and a `[quick]` toggle is what `toggle_state`
/// says (None: unknown, so no entry for it). The positions come from the catalog, which builds each
/// `Builtin` index from `BUILTINS`, so the lookup finds its entry.
pub fn known_builtin_states(entries: &[Entry], dnd: bool, toggle_state: &dyn Fn(Toggle) -> Option<bool>) -> Vec<(usize, bool)> {
    let mut known = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let EntryKind::Builtin(builtin_index) = entry.kind else { continue };
        let Some(builtin) = BUILTINS.get(builtin_index) else { continue };
        match builtin.action {
            BuiltinAction::Dnd => known.push((index, dnd)),
            BuiltinAction::Toggle(toggle) => {
                if let Some(on) = toggle_state(toggle) {
                    known.push((index, on));
                }
            }
            _ => {}
        }
    }
    known
}
