//! `polkit-agent-helper-1`: its lines, the answer it reads, one run of it, and the conversation over its runs.

pub mod conversation;
pub mod event;
pub mod line;
pub mod line_buffer;
pub mod response;
pub mod session;

#[cfg(test)]
mod tests;
