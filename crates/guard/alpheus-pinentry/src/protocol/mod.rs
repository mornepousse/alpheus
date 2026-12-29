//! gpg-agent's side: the Assuan grammar, the line reader and the session's state.

pub mod assuan;
pub mod card_ask;
pub mod got;
pub mod lines;
pub mod session;
pub mod step;
pub mod texts;

#[cfg(test)]
mod tests;
