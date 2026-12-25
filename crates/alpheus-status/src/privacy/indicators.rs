//! The privacy indicators' model: which apps hold the microphone, the camera or the screen.
//! It also says what the bar and the popup show of it.
//!
//! Never: read a clock, a file or a socket, start a thread or a process, run a command, or panic.
//! See: docs/features/privacy.md, docs/decisions.md ("Every stream that records the microphone
//!   lights it")

use crate::privacy::holders::Holders as _;
use crate::privacy::ignoring::Ignoring as _;
use alpheus_vocab::privacy::capture::Capture;
use alpheus_vocab::privacy::indicator::Indicator;
use std::borrow::Cow;
use std::time::Duration;
use std::time::Instant;

/// An indicator going off stays shown this long, so that a stream that renegotiates
/// never blinks. See docs/decisions.md, "An indicator going off stays shown for half a
/// second".
pub const OFF_DELAY: Duration = Duration::from_millis(500);

/// The name the screen shows while alpheus records it.
pub const RECORDER: &str = "alpheus";

/// The bar's merge of what PipeWire, the video devices and the compositor say: the ignore list, the compositor's release hold, the off-delay and the default source's
/// mute. Time is passed in, never read.
#[derive(Debug, Clone)]
pub struct Privacy {
    ignore: Vec<String>,
    /// PipeWire's last capture, the ignored names already removed.
    pw: Capture,
    mic_muted: bool,
    /// The holders of the video devices, the ignored names already removed (the camera scan's).
    devices: Indicator,
    /// The compositor says a screen is being cast.
    casting: bool,
    /// After a release: the instant it counts, when the hold ends.
    release_at: Option<Instant>,
    /// alpheus itself records the screen (`captures/record/mod.rs`): the screen shows `alpheus`, unless
    /// the ignore list names it.
    recording: bool,
    shown: Capture,
    /// Per indicator (microphone, camera, screen): when it goes off, once it is no longer live.
    off_at: [Option<Instant>; 3],
}

impl Privacy {
    pub fn new(ignore: Vec<String>) -> Privacy {
        Privacy {
            ignore,
            pw: Capture::default(),
            devices: Indicator::default(),
            mic_muted: false,
            casting: false,
            release_at: None,
            recording: false,
            shown: Capture::default(),
            off_at: [None; 3],
        }
    }

    /// PipeWire's capture (`None`: the sound source is down, counted as nothing captured) and the
    /// default source's mute. True when what is shown changed.
    pub fn set_sound(&mut self, capture: Option<&Capture>, mic_muted: bool, now: Instant) -> bool {
        self.expire_cast(now);
        let pw = match (capture, self.ignore.is_empty()) {
            (Some(c), true) => c.clone(),
            (Some(c), false) => c.without(&self.ignore),
            (None, _) => Capture::default(),
        };
        let muted_flipped = self.mic_muted != mic_muted;
        if pw == self.pw && !muted_flipped {
            return false;
        }
        self.pw = pw;
        self.mic_muted = mic_muted;
        // `settle` is the left operand, so it always runs; a mute flip alone counts as a change.
        self.settle(now) || muted_flipped
    }

    /// The holders of the video devices, as a scan found them. True when what is shown changed.
    pub fn set_devices(&mut self, camera: Indicator, now: Instant) -> bool {
        self.expire_cast(now);
        let devices = camera.without(&self.ignore);
        if devices == self.devices {
            return false;
        }
        self.devices = devices;
        self.settle(now)
    }

    /// The compositor's casting, and how long its release still counts. True when what is shown
    /// changed.
    pub fn set_casting(&mut self, casting: bool, hold: Duration, now: Instant) -> bool {
        self.expire_cast(now);
        let mut changed = false;
        if casting {
            if !self.casting || self.release_at.is_some() {
                self.casting = true;
                self.release_at = None;
                changed |= self.settle(now);
            }
        } else if self.casting {
            self.casting = false;
            self.release_at = Some(now + hold);
            self.expire_cast(now);
            changed |= self.settle(now);
        }
        changed
    }

    /// Whether alpheus records the screen (its own recorder, which PipeWire and the compositor may
    /// not see). True when what is shown changed. See docs/decisions.md, "Recording is the external
    /// tool's, driven and stopped by alpheus".
    pub fn set_recording(&mut self, recording: bool, now: Instant) -> bool {
        self.expire_cast(now);
        if recording == self.recording {
            return false;
        }
        self.recording = recording;
        self.settle(now)
    }

    /// The earliest instant at which `due` has something to apply: a pending off, or the end of
    /// the off-delay that follows a compositor release (shown only while PipeWire does not hold the
    /// screen).
    pub fn deadline(&self) -> Option<Instant> {
        let mut earliest = None;
        for off in self.off_at.iter().flatten() {
            keep_earliest(&mut earliest, *off);
        }
        if let Some(release) = self.release_at
            && self.shown.screen.active()
            && !self.pw.screen.active()
        {
            keep_earliest(&mut earliest, release + OFF_DELAY);
        }
        earliest
    }

    /// Applies the offs that are due at `now`. True when what is shown changed.
    pub fn due(&mut self, now: Instant) -> bool {
        self.expire_cast(now);
        let mut changed = false;
        for i in 0..3 {
            if let Some(t) = self.off_at[i]
                && t <= now
            {
                self.off_at[i] = None;
                let live = self.live(i).into_owned();
                if *self.slot(i) != live {
                    *self.slot_mut(i) = live;
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn shown(&self) -> &Capture {
        &self.shown
    }

    pub fn mic_muted(&self) -> bool {
        self.mic_muted
    }

    /// A compositor release whose hold has ended stops counting. The screen, if PipeWire does not
    /// hold it, then goes off one delay after the release itself (only a pending off is set).
    fn expire_cast(&mut self, now: Instant) {
        if let Some(r) = self.release_at
            && r <= now
        {
            self.release_at = None;
            if !self.pw.screen.active() && self.shown.screen.active() {
                // `get_or_insert` keeps an off already pending rather than push it back.
                self.off_at[2].get_or_insert(r + OFF_DELAY);
            }
        }
    }

    /// What indicator `i` (0 microphone, 1 camera, 2 screen) is right now, before the off-delay. The
    /// screen is lit, with no name, while the compositor casts (or its release is still on hold)
    /// and PipeWire names nobody. The camera is PipeWire's and the video devices' holders together.
    fn live(&self, i: usize) -> Cow<'_, Indicator> {
        let pw = match i {
            0 => &self.pw.mic,
            1 => &self.pw.camera,
            _ => &self.pw.screen,
        };
        let casting = i == 2 && !pw.active() && (self.casting || self.release_at.is_some());
        if i == 2 && self.recording {
            // alpheus's own recorder, beside whoever else holds the screen; the ignore list applies
            // to its name as to any.
            let ours = Indicator { names: vec![RECORDER.to_string()], unnamed: false }.without(&self.ignore);
            let held = if casting { Indicator { names: Vec::new(), unnamed: true } } else { pw.clone() };
            Cow::Owned(held.merged(&ours))
        } else if casting {
            Cow::Owned(Indicator { names: Vec::new(), unnamed: true })
        } else if i == 1 && self.devices.active() {
            Cow::Owned(pw.merged(&self.devices))
        } else {
            Cow::Borrowed(pw)
        }
    }

    fn slot(&self, i: usize) -> &Indicator {
        match i {
            0 => &self.shown.mic,
            1 => &self.shown.camera,
            _ => &self.shown.screen,
        }
    }

    fn slot_mut(&mut self, i: usize) -> &mut Indicator {
        match i {
            0 => &mut self.shown.mic,
            1 => &mut self.shown.camera,
            _ => &mut self.shown.screen,
        }
    }

    /// An indicator that is live is shown at once; one that is shown and no longer live goes off one
    /// delay from now, unless a pending off already counts. True when what is shown changed.
    fn settle(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for i in 0..3 {
            let live = self.live(i);
            let (active, differs) = (live.active(), *self.slot(i) != *live);
            // The live value is copied out only when it will be stored: it borrows `self`, which
            // `slot_mut` needs to change.
            let update = if active && differs { Some(live.into_owned()) } else { None };
            if active {
                self.off_at[i] = None;
                if let Some(live) = update {
                    *self.slot_mut(i) = live;
                    changed = true;
                }
            } else if self.slot(i).active() {
                self.off_at[i].get_or_insert(now + OFF_DELAY);
            }
        }
        changed
    }
}

/// `best` becomes `t` when `t` is earlier, or when `best` is still empty.
fn keep_earliest(best: &mut Option<Instant>, t: Instant) {
    match *best {
        Some(b) if b <= t => {}
        _ => *best = Some(t),
    }
}
