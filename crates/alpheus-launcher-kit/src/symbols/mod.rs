//! The symbol tables behind the `:` prefix, read-only and generated.
//!
//! They are `&'static str`s of lines (see
//! `tables/mod.rs` and `line.rs`; the data's notice is in NOTICE). A row of the list is the byte offset
//! of its line. Pure: no thread, no command, nothing can panic.

pub mod fold;
pub mod line;
pub mod lookup;
pub mod row;
pub mod set;
pub mod table;
mod tables;
#[cfg(test)]
mod tests;
pub mod tone;
