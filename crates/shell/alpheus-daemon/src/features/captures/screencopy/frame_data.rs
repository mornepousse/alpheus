//! `FrameData`, the user data of one screencopy frame: the state of its capture.
//!
//! That state runs from the buffer the compositor announces to the one answer.

use super::capture_done::CaptureDone;
use super::capture_error::CaptureError;
use alpheus_captures::pixels::format::Format;
use alpheus_captures::pixels::frame::Frame;
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::client::protocol::wl_shm;
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle, WEnum};
use smithay_client_toolkit::reexports::protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::{
    Event, Flags, ZwlrScreencopyFrameV1,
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

// Any state with `delegate_dispatch2!` dispatches the frame's events here.
impl<D> Dispatch2<ZwlrScreencopyFrameV1, D> for FrameData {
    fn event(&self, _: &mut D, frame: &ZwlrScreencopyFrameV1, event: Event, _: &Connection, _: &QueueHandle<D>) {
        self.handle(frame, event);
    }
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
    /// The state of a capture just asked for: its answer to give, nothing announced yet.
    pub(super) fn new(shm: Shm, done: CaptureDone) -> FrameData {
        FrameData(Mutex::new(Grab { shm, done: Some(done), shape: None, held: None, y_invert: false }))
    }

    /// The capture gave up: its answer and its buffer are dropped, the frame will answer nobody.
    pub(super) fn cancel(&self) {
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
