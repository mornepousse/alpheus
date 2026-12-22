//! The listed mappers of `map_routing.rs`: the decisions on a feature's state each still holds. Data
//! only; the counting is in the sibling file. Sorted by name, a row only goes down, target none.

pub const DECISIONS_BY_MAPPER: &[(&str, usize)] = &[
    // The output manager's timer is armed only when there is a manager.
    ("map_displays", 1),
    // The muted bell is shown only without a server (`muted_bell`'s verdict is read in the head).
    ("map_dnd", 1),
    // The panel's `told` and the view `published` are read in a head: Shield's own answer should carry them.
    ("map_shield", 2),
];
