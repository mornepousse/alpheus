//! The services the bar follows on the session bus: players, the user's units, the appearance.

pub mod appearance;
pub mod mpris;
pub mod user_units;

#[cfg(test)]
mod tests;
