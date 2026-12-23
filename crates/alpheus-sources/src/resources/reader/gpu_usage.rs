//! `GpuUsage`, the card read for usage, and the cadence of its reads.

use super::*;
use crate::resources::reader::gpu::Card;
use crate::resources::reader::gpu::busy_from_idle;
use crate::resources::reader::gpu::idle_ms;
use crate::resources::reader::gpu::pick_card;
use crate::resources::reader::gpu::read_amdgpu;
use crate::resources::reader::gpu::runtime_active;
use crate::resources::reader::gpu::spacing;
use crate::resources::reader::gpu_driver::GpuDriver;

/// What a pass of `GpuUsage::read` did, which the hwmon read of `both` follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UsagePass {
    /// No card: nothing to keep asleep.
    NoCard,
    /// The card is not awake: nothing read, nothing shown.
    Asleep,
    /// Too soon after the last read: the last figures repeat.
    Repeat,
    /// The usage files were read.
    Read,
}

/// The card read for usage (or, in `temp`, only kept for the cadence of a named secondary card's
/// hwmon), picked again (throttled) once its directory is gone; read at most once per `spacing`,
/// never while it is not awake (docs/decisions.md, "A GPU's usage is read without keeping it awake").
pub(super) struct GpuUsage {
    pub(super) hint: String,
    pub(super) card: Option<Card>,
    /// False in `temp`: the gate only, no usage file opened.
    pub(super) reads_usage: bool,
    /// True in `both`: the temperature is the card's own hwmon (`card_temperature`), not the
    /// sensor picked by name.
    pub(super) card_temp: bool,
    /// Read when the card is picked and again each time it wakes: a delay changed while it slept
    /// (powertop, a udev rule) is followed from then on.
    pub(super) spacing: Option<Duration>,
    /// Whether the last pass found the card not awake.
    pub(super) asleep: bool,
    /// When the usage files were last read; None until then and after the card slept.
    pub(super) read_at: Option<Instant>,
    /// The figures of the last read, repeated between throttled reads.
    pub(super) last: (Option<GpuBusy>, Option<u8>),
    /// The hwmon temperature of the last read (`both`, or `temp`'s gate), repeated likewise.
    pub(super) temperature: Option<i16>,
    /// The previous idle reading of an Intel card and when, the estimate's baseline; dropped when the
    /// card sleeps, so no difference spans a suspension.
    pub(super) idle: Option<(u64, Instant)>,
    /// Ticks left before picking again while there is no card.
    pub(super) retry_in: u32,
}

impl GpuUsage {
    pub(super) fn new(hint: &str, card: Option<Card>, reads_usage: bool, card_temp: bool) -> GpuUsage {
        let mut usage = GpuUsage {
            hint: hint.to_string(),
            card: None,
            reads_usage,
            card_temp,
            spacing: None,
            asleep: false,
            read_at: None,
            last: (None, None),
            temperature: None,
            idle: None,
            retry_in: 0,
        };
        usage.set(card);
        usage
    }

    pub(super) fn set(&mut self, card: Option<Card>) {
        self.spacing = card.as_ref().and_then(spacing);
        self.asleep = false;
        self.retry_in = if card.is_some() { 0 } else { RETRY_EMPTY_EVERY_TICKS };
        self.card = card;
        self.forget();
    }

    pub(super) fn forget(&mut self) {
        self.read_at = None;
        self.last = (None, None);
        self.temperature = None;
        self.idle = None;
    }

    /// One pass; the figures are in `last`. A card that is gone is picked again at once, no card is
    /// picked again every `RETRY_EMPTY_EVERY_TICKS`.
    pub(super) fn read(&mut self, root: &Path, now: Instant) -> UsagePass {
        if self.card.as_ref().is_some_and(|c| !c.dir.exists()) {
            self.set(pick_card(root, &self.hint));
        } else if self.card.is_none() {
            match self.retry_in.checked_sub(1) {
                Some(n) => self.retry_in = n,
                None => self.set(pick_card(root, &self.hint)),
            }
        }
        let Some(card) = &self.card else { return UsagePass::NoCard };
        // runtime_status first, before any usage file is opened: opening one wakes a sleeping card
        // (i915, xe) or holds up one going to sleep.
        if !runtime_active(card) {
            self.forget();
            self.asleep = true;
            return UsagePass::Asleep;
        }
        if self.asleep {
            self.asleep = false;
            self.spacing = spacing(card);
        }
        let due = match (self.spacing, self.read_at) {
            (Some(spacing), Some(at)) => now.duration_since(at) >= spacing,
            _ => true,
        };
        if !due {
            return UsagePass::Repeat;
        }
        self.read_at = Some(now);
        self.last = match card.driver {
            _ if !self.reads_usage => (None, None),
            GpuDriver::Amdgpu => {
                let (busy, vram) = read_amdgpu(card);
                (busy.map(|percent| GpuBusy { percent, idle_based: false }), vram)
            }
            GpuDriver::I915 | GpuDriver::Xe => {
                let idle = idle_ms(card).map(|ms| (ms, now));
                let busy = self.idle.zip(idle).and_then(|(prev, now)| busy_from_idle(prev, now));
                self.idle = idle;
                (busy.map(|percent| GpuBusy { percent, idle_based: true }), None)
            }
        };
        UsagePass::Read
    }
}
