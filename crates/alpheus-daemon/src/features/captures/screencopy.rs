//! The only file that speaks `zwlr_screencopy_manager_v1`: one output captured into one shm buffer,
//! handed over as a `Frame` (`frame`, the pure side: formats, crop, rotation).
//!
//! Never: capture anything but the output it is given, or more than once per `request`; keep a pool,
//! a buffer or a pixel once the capture is answered; log a size, a format or an output name.
//! See: docs/features/captures.md

use super::frame::Transform;
pub(crate) use super::frame::buffer_area;
#[cfg(test)]
pub(crate) use super::frame::map_area;
pub use super::frame::{Format, Frame, to_rgba};
use crate::wayland::App;
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_output::{self, WlOutput};
use smithay_client_toolkit::reexports::client::protocol::wl_shm;
use smithay_client_toolkit::reexports::client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use smithay_client_toolkit::reexports::protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{Event, Flags, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};
use smithay_client_toolkit::shm::{
    Shm,
    slot::{Buffer, SlotPool},
};
use std::sync::Mutex;

/// The widest or tallest capture taken (a compositor announcing more is refused).
const MAX_SIDE: u32 = 16384;
/// The most bytes one capture buffer may hold (256 MiB: an 8K by 8K output).
const MAX_BYTES: u64 = 256 << 20;

/// The protocol's transform as the frame's maths name it; a value this build does not know is read
/// as no turn.
pub(crate) fn transform_of(transform: wl_output::Transform) -> Transform {
    match transform {
        wl_output::Transform::_90 => Transform::_90,
        wl_output::Transform::_180 => Transform::_180,
        wl_output::Transform::_270 => Transform::_270,
        wl_output::Transform::Flipped => Transform::Flipped,
        wl_output::Transform::Flipped90 => Transform::Flipped90,
        wl_output::Transform::Flipped180 => Transform::Flipped180,
        wl_output::Transform::Flipped270 => Transform::Flipped270,
        _ => Transform::Normal,
    }
}

/// The shm side of a `Format`: what `wl_shm` calls it, if it is one we read.
fn format_from_shm(f: wl_shm::Format) -> Option<Format> {
    match f {
        wl_shm::Format::Argb8888 => Some(Format::Argb8888),
        wl_shm::Format::Xrgb8888 => Some(Format::Xrgb8888),
        wl_shm::Format::Abgr8888 => Some(Format::Abgr8888),
        wl_shm::Format::Xbgr8888 => Some(Format::Xbgr8888),
        _ => None,
    }
}

/// What `wl_shm` calls `format`.
fn format_to_shm(format: Format) -> wl_shm::Format {
    match format {
        Format::Argb8888 => wl_shm::Format::Argb8888,
        Format::Xrgb8888 => wl_shm::Format::Xrgb8888,
        Format::Abgr8888 => wl_shm::Format::Abgr8888,
        Format::Xbgr8888 => wl_shm::Format::Xbgr8888,
    }
}

/// Why a capture gave no frame. Never carries text: the glue logs a fixed word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureError {
    /// The compositor said `failed` (the output went away, a mode change, a refusal).
    Failed,
    /// No pixel format it offered is one we read, or the size it announced is absurd.
    Unsupported,
    /// The shared buffer could not be made.
    Buffer,
}

/// What a capture's answer is handed to: called exactly once, on the daemon's thread, from the
/// Wayland dispatch. The glue sends the result to its mail.
pub type CaptureDone = Box<dyn FnOnce(Result<Frame, CaptureError>) + Send>;

/// The bound screencopy manager. Binding it costs nothing at rest; absent, the captures are off.
pub struct Screencopy {
    manager: ZwlrScreencopyManagerV1,
}

impl Screencopy {
    /// Binds the manager (versions 1 to 3); `None` when the compositor has none.
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Option<Screencopy>
    where
        D: Dispatch<ZwlrScreencopyManagerV1, ()> + 'static,
    {
        let manager = globals.bind::<ZwlrScreencopyManagerV1, _, _>(qh, 1..=3, ()).ok()?;
        Some(Screencopy { manager })
    }

    /// Asks for one frame of `output`, cursor not drawn. `done` is called once with the frame or
    /// the error, unless the returned `PendingFrame` is cancelled first; `shm` only lends its
    /// `wl_shm` to the frame's own pool.
    pub fn request<D>(&self, output: &WlOutput, shm: &Shm, qh: &QueueHandle<D>, done: CaptureDone) -> PendingFrame
    where
        D: Dispatch<ZwlrScreencopyFrameV1, FrameData> + 'static,
    {
        let grab = Grab { shm: Shm::from(shm.wl_shm().clone()), done: Some(done), shape: None, held: None, y_invert: false };
        PendingFrame(self.manager.capture_output(0, output, qh, FrameData(Mutex::new(grab))))
    }
}

/// A frame asked for and not yet answered. Cancelling it (a capture that gave up waiting) destroys the
/// frame object and drops its answer and its buffer, so a late `ready` is never delivered; dropping
/// it without cancelling leaves the request to answer as usual.
pub struct PendingFrame(ZwlrScreencopyFrameV1);

impl PendingFrame {
    /// Gives the frame up: no answer will be delivered and the buffer goes with it.
    pub fn cancel(self) {
        if let Some(data) = self.0.data::<FrameData>() {
            data.cancel();
        }
        self.0.destroy();
    }
}

impl App {
    /// Asks for one frame of `output`; None (and `done` never called) when the compositor has no
    /// screencopy. The one capture at a time rule is the caller's.
    pub fn capture_output(&self, output: &WlOutput, qh: &QueueHandle<App>, done: CaptureDone) -> Option<PendingFrame> {
        self.screencopy.as_ref().map(|s| s.request(output, &self.shm, qh, done))
    }
}

// The manager has no events.
delegate_noop!(App: ignore ZwlrScreencopyManagerV1);

// Any state with `delegate_dispatch2!` dispatches the frame's events here.
impl<D> Dispatch2<ZwlrScreencopyFrameV1, D> for FrameData {
    fn event(&self, _: &mut D, frame: &ZwlrScreencopyFrameV1, event: Event, _: &Connection, _: &QueueHandle<D>) {
        self.handle(frame, event);
    }
}

/// The user data of one frame: the state of its capture.
pub struct FrameData(Mutex<Grab>);

/// What the compositor announced for the buffer.
struct Shape {
    format: Format,
    width: u32,
    height: u32,
    stride: u32,
}

struct Grab {
    shm: Shm,
    /// Taken at the answer, so it runs once.
    done: Option<CaptureDone>,
    shape: Option<Shape>,
    /// The pool and buffer between `copy` and the answer.
    held: Option<(SlotPool, Buffer)>,
    y_invert: bool,
}

impl Grab {
    /// Makes the buffer announced and asks the compositor to fill it.
    fn copy(&mut self, frame: &ZwlrScreencopyFrameV1) -> Result<(), CaptureError> {
        if self.held.is_some() {
            return Ok(());
        }
        let s = self.shape.as_ref().ok_or(CaptureError::Unsupported)?;
        let len = u64::from(s.stride) * u64::from(s.height);
        let mut pool = SlotPool::new(len as usize, &self.shm).map_err(|_| CaptureError::Buffer)?;
        let (buffer, _) = pool
            .create_buffer(s.width as i32, s.height as i32, s.stride as i32, format_to_shm(s.format))
            .map_err(|_| CaptureError::Buffer)?;
        frame.copy(buffer.wl_buffer());
        self.held = Some((pool, buffer));
        Ok(())
    }

    /// The frame, read out of the buffer, which is dropped with its pool.
    fn frame(&mut self) -> Result<Frame, CaptureError> {
        let (mut pool, buffer) = self.held.take().ok_or(CaptureError::Failed)?;
        let s = self.shape.as_ref().ok_or(CaptureError::Failed)?;
        let len = (u64::from(s.stride) * u64::from(s.height)) as usize;
        let canvas = buffer.canvas(&mut pool).ok_or(CaptureError::Buffer)?;
        let data = canvas.get(..len).ok_or(CaptureError::Buffer)?.to_vec();
        Ok(Frame { width: s.width, height: s.height, stride: s.stride, format: s.format, y_invert: self.y_invert, data })
    }
}

impl FrameData {
    /// The capture gave up: its answer and its buffer are dropped, the frame will answer nobody.
    fn cancel(&self) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.done = None;
        g.held = None;
    }

    /// One event of the frame. Every path ends in one `done` call and the frame's destruction.
    pub fn handle(&self, frame: &ZwlrScreencopyFrameV1, event: Event) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // Cancelled (or already answered): an event that still arrives is for nobody.
        if g.done.is_none() {
            return;
        }
        let answer = match event {
            Event::Buffer { format, width, height, stride } => {
                // Version 3 announces several buffers: the first shm one we read is kept.
                if g.shape.is_none()
                    && let WEnum::Value(f) = format
                    && let Some(format) = format_from_shm(f)
                    && width > 0
                    && height > 0
                    && width <= MAX_SIDE
                    && height <= MAX_SIDE
                    && stride >= width.saturating_mul(4)
                    && u64::from(stride) * u64::from(height) <= MAX_BYTES
                {
                    g.shape = Some(Shape { format, width, height, stride });
                }
                // Before version 3 there is no `buffer_done`: the one `buffer` event is the cue.
                if frame.version() < 3 { g.copy(frame).err().map(Err) } else { None }
            }
            Event::BufferDone => g.copy(frame).err().map(Err),
            Event::Flags { flags } => {
                g.y_invert = matches!(flags, WEnum::Value(f) if f.contains(Flags::YInvert));
                None
            }
            Event::Ready { .. } => Some(g.frame()),
            Event::Failed => Some(Err(CaptureError::Failed)),
            _ => None,
        };
        if let Some(result) = answer {
            g.held = None;
            let done = g.done.take();
            drop(g);
            frame.destroy();
            if let Some(done) = done {
                done(result);
            }
        }
    }
}
