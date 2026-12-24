//! The symbol tables behind the `:` prefix: read-only `&'static str`s of generated lines (see
//! `tables/mod.rs` and `line.rs`; the data's notice is in NOTICE). A row of the list is the byte offset
//! of its line. Pure: no thread, no command, nothing can panic.

mod fold;
pub mod line;
pub mod lookup;
pub mod row;
pub mod set;
pub mod table;
mod tables;
#[cfg(test)]
mod tests;
mod tone;

pub use fold::fold;
pub use tone::with_tone;
