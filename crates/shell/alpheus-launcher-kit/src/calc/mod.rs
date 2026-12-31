//! The launcher's calculator: a pure evaluator over exact `i128` values that fall back to `f64`.
//! A hand-written lexer and a depth-counted recursive-descent parser; `%` is the truncated
//! remainder, as in Rust and C. No state, no I/O.

pub mod answer;
mod arith;
pub mod calc_error;
mod dev;
pub mod evaluate;
#[cfg(test)]
mod tests;
mod units;
