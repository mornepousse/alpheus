//! The only folder that speaks `zwlr_screencopy_manager_v1`: one output captured into one shm buffer.
//!
//! The buffer is handed over as a `Frame` (`frame`, the pure side: formats, crop, rotation).
//!
//! Never: capture anything but the output it is given, or more than once per `request`; keep a pool,
//! a buffer or a pixel once the capture is answered; log a size, a format or an output name.
//! See: docs/features/captures.md

pub mod capture_done;
pub mod capture_error;
pub mod frame_data;
pub mod manager;
pub mod pending_frame;
pub mod transform;
