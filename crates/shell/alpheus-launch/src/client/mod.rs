//! The request sent on the socket and its answer turned into the output and the exit code.

pub mod client_error;
mod reply;
pub mod run;
mod too_old;

#[cfg(test)]
mod tests;
