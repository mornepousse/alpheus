//! What a capture leaves: the delivery and its worker, the paths, the recorder and the external tools.

pub mod deliver;
#[cfg(test)]
mod deliver_cause_tests;
pub mod delivery;
pub mod paths;
pub mod record;
pub mod tool_files;
pub mod tools;

/// The front door: what the daemon's startup names of the delivery and of the recorder.
pub use deliver::remove_stale;
pub use record::STOP_LIMIT as RECORD_STOP_LIMIT;

#[cfg(test)]
mod tests;
