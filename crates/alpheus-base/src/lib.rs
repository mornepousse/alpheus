//! The daemon's plain helpers: nothing that names a feature, a surface, a bus or a protocol.
pub mod argv;
pub mod clock;
pub mod images;
pub mod inotify;
pub mod log;
pub mod nonblocking;
pub mod state_file;
pub mod sys;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod text;
pub mod width;
