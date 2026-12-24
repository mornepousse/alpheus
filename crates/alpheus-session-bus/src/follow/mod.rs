//! The services the bar follows as a client of the session bus: the players, the user's units, the appearance setting.

pub mod appearance;
pub mod mpris;
pub mod user_units;

#[cfg(test)]
mod tests;
