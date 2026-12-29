//! The decode thread's body: each frame made and mailed, the loop's go awaited, `Done` sent whatever way it ends.

use crate::features::wallpaper::app::WallpaperMail;
use crate::features::wallpaper::decode::Deliver;
use crate::features::wallpaper::decode::refused::Refused;
use crate::features::wallpaper::decode::size::Size;
use crate::features::wallpaper::surface::Frame;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::Receiver;

/// Sends `Done` when dropped, whatever way the thread leaves: no path out of it leaves `Job`
/// running.
struct Ending<'a, S: Fn(WallpaperMail) -> bool> {
    send: &'a S,
    generation: u64,
    outcome: Result<(), Refused>,
}

impl<S: Fn(WallpaperMail) -> bool> Drop for Ending<'_, S> {
    fn drop(&mut self) {
        let _ = (self.send)(WallpaperMail::Done { generation: self.generation, outcome: self.outcome });
    }
}

/// A frame's pool made and drawn, on the thread that calls it.
pub(super) type MakeFrame<'a> = &'a dyn Fn(Size, &dyn Fn(&mut [u8])) -> Option<Frame>;

/// The thread's body: `body` (the decode) delivers each frame, made by `make` here and sent through
/// the mail, and waits for the loop's go on `gate` (a dropped sender ends it). A panic of `body` is
/// `NotAnImage`.
pub(super) fn run_thread<S, B>(send: &S, make: MakeFrame, generation: u64, gate: &Receiver<()>, body: B)
where
    S: Fn(WallpaperMail) -> bool,
    B: FnOnce(&mut Deliver) -> Result<(), Refused>,
{
    let mut ending = Ending { send, generation, outcome: Err(Refused::NotAnImage) };
    let mut deliver = |size, fill: &dyn Fn(&mut [u8])| {
        let frame = make(size, fill);
        send(WallpaperMail::Frame { generation, size, frame }) && gate.recv().is_ok()
    };
    ending.outcome = catch_unwind(AssertUnwindSafe(|| body(&mut deliver))).unwrap_or(Err(Refused::NotAnImage));
}
