//! Each compositor's answers and events folded into the normalised state: text in, state out, no socket.

pub mod hypr;
pub mod mango;
pub mod niri;
pub mod sway;

#[cfg(test)]
mod tests;
