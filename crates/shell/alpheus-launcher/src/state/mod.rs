//! The launcher's state, split by concern: the model, its key rules, the actions and the history.
//!
//! The model holds the query, the mode and its prefixes, the
//! selection and the visible results, what Enter and Ctrl+Enter activate. Wayland feeds it keys and
//! applies the `Outcome`; nothing here touches the session.

pub mod action_list;
pub mod activation;
pub mod clip_act;
pub mod clip_edit;
pub mod file_action;
pub mod launcher;
pub mod origin;
pub mod outcome;
pub mod queries;

// The kill list, the Tools menu and the clipboard (other features of the daemon) name these three here, not a file of this role.
pub use clip_edit::ClipEdit;
pub use launcher::Launcher;
