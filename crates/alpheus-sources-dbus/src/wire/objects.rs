//! `Objects`, the answer of `GetManagedObjects`: each object's interfaces and their properties.

use crate::wire::props::Props;

use std::collections::BTreeMap;

/// An ObjectManager's objects: path → interface → properties.
pub type Objects = BTreeMap<String, BTreeMap<String, Props>>;
