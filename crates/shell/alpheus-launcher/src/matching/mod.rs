//! Matching and ranking: `nucleo-matcher`, then frecency from the history.
//!
//! The matcher gives fzf scoring, smart case and Unicode folding. Pure: the lists come in through `Query`, the hits go out as indices. The `Ranker`
//! owns the matcher's scratch memory, built at open and dropped at close.

pub mod hit;
pub mod mode;
pub mod program;
pub mod query;
pub mod ranker;
pub mod source;
mod symbol_rank;
#[cfg(test)]
mod tests;
pub mod timer_query;
pub mod tool_groups;
pub mod tool_hit_row;

// The kill list (another feature of the daemon) asks which mode is open: it names `Mode` here, not a file of this role.
pub use mode::Mode;
