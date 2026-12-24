//! The failed-units module: the notice's rule (`model/`) and where the user manager's count starts.

mod start;
#[cfg(test)]
mod tests;

/// The feature's object, held by `App` under this path: its front door.
pub use alpheus_notify::failed::notice::Notice;
pub(crate) use start::start_plan;
