//! `Table`, one set's English and French tables.

use super::set::Set;

/// One set's English and French tables, line for line.
pub struct Table {
    pub set: Set,
    pub en: &'static str,
    pub fr: &'static str,
}
