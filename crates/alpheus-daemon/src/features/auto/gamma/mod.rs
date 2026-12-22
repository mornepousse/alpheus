//! The only file that speaks `zwlr_gamma_control_manager_v1`: one gamma control per output, held
//! only while the screen is warm. At day (6500 K) every control is destroyed, which gives the
//! compositor's own ramp back; the manager is bound only with `[auto] night_light`. A control that
//! fails (another gamma client holds the output, or the output refuses gamma) is left alone until the
//! day; `in_use` says so only when every control asked for has failed.
//!
//! Never: hold a control by day; write a table to a control whose size is not known yet; bind the
//! manager without the key; keep an unbounded list of outputs; name an output's make or model.
//! See: docs/decisions.md ("Night light writes gamma, from one file"), docs/features/auto.md

use super::night::{DAY_KELVIN, ramp_entry, whitepoint};
use crate::wayland::{App, Binder};
use alpheus_base::log::write as log;
use smithay_client_toolkit::reexports::client::protocol::wl_output::WlOutput;
use smithay_client_toolkit::reexports::client::{Connection, Dispatch, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols_wlr::gamma_control::v1::client::{
    zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1,
    zwlr_gamma_control_v1::{self, ZwlrGammaControlV1},
};
use std::fs::File;
use std::io::{Seek, Write};
use std::os::fd::{AsFd, FromRawFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};

/// Outputs followed; a screen farm past it is left as it is.
const MAX_OUTPUTS: usize = 16;
/// The largest gamma size written (compositors give 256 to 4096).
const MAX_SIZE: u32 = 16_384;

const LOG_ABSENT: &str = "night light: the compositor offers no gamma control";
const LOG_FAILED: &str = "night light: a gamma control failed";
const LOG_WRITE: &str = "night light: a gamma table could not be written";

/// What the bookkeeping asks of the protocol, by output id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Create(u32),
    Destroy(u32),
}

/// Which outputs there are and which hold a control, without Wayland.
#[derive(Debug)]
pub(crate) struct Controls {
    outputs: Vec<u32>,
    held: Vec<u32>,
    kelvin: u16,
}

impl Controls {
    pub(crate) fn new() -> Controls {
        Controls { outputs: Vec::new(), held: Vec::new(), kelvin: DAY_KELVIN }
    }

    /// An output appears: it takes a control at once when the screen is warm.
    pub(crate) fn added(&mut self, id: u32) -> Option<Step> {
        if self.outputs.contains(&id) || self.outputs.len() >= MAX_OUTPUTS {
            return None;
        }
        self.outputs.push(id);
        self.warm_hold(id)
    }

    /// An output goes, with its control.
    pub(crate) fn removed(&mut self, id: u32) -> Option<Step> {
        self.outputs.retain(|&o| o != id);
        let at = self.held.iter().position(|&h| h == id)?;
        self.held.swap_remove(at);
        Some(Step::Destroy(id))
    }

    /// The temperature in force: at day every control goes, otherwise each output has one.
    pub(crate) fn apply(&mut self, kelvin: u16) -> Vec<Step> {
        self.kelvin = kelvin;
        if kelvin >= DAY_KELVIN {
            return self.held.drain(..).map(Step::Destroy).collect();
        }
        let outputs = self.outputs.clone();
        outputs.into_iter().filter_map(|id| self.warm_hold(id)).collect()
    }

    fn warm_hold(&mut self, id: u32) -> Option<Step> {
        if self.kelvin >= DAY_KELVIN || self.held.contains(&id) {
            return None;
        }
        self.held.push(id);
        Some(Step::Create(id))
    }
}

/// What a control's events need: kept on its proxy, shared with the owner.
#[derive(Debug)]
struct ControlData {
    /// The ramp size the compositor announced; 0 until then.
    size: AtomicU32,
    /// A `failed` event came: the proxy is destroyed already.
    dead: AtomicBool,
    kelvin: Arc<AtomicU16>,
}

impl ControlData {
    fn new(kelvin: Arc<AtomicU16>) -> ControlData {
        ControlData { size: AtomicU32::new(0), dead: AtomicBool::new(false), kelvin }
    }

    /// The table to write now, as (size, kelvin): none while the size is unknown or out of bounds,
    /// at day, or once the control failed.
    fn table(&self) -> Option<(u32, u16)> {
        let size = self.size.load(Ordering::Relaxed);
        let kelvin = self.kelvin.load(Ordering::Relaxed);
        let usable = !self.dead.load(Ordering::Relaxed) && (2..=MAX_SIZE).contains(&size) && kelvin < DAY_KELVIN;
        usable.then_some((size, kelvin))
    }

    /// The compositor announced the size: remember it and give the table to write.
    fn size_arrived(&self, size: u32) -> Option<(u32, u16)> {
        self.size.store(size, Ordering::Relaxed);
        self.table()
    }
}

struct Live {
    id: u32,
    control: ZwlrGammaControlV1,
    data: Arc<ControlData>,
}

/// The night light's gamma: the manager and the controls it holds.
pub(crate) struct Gamma {
    manager: ZwlrGammaControlManagerV1,
    model: Controls,
    outputs: Vec<(u32, WlOutput)>,
    live: Vec<Live>,
    kelvin: Arc<AtomicU16>,
}

impl Gamma {
    /// Binds the manager; None, and a fixed line, when the compositor has none.
    pub(crate) fn bind(globals: &impl Binder, qh: &QueueHandle<App>) -> Option<Gamma> {
        let Ok(manager) = globals.bind_one::<ZwlrGammaControlManagerV1, _>(qh, 1..=1, ()) else {
            log(LOG_ABSENT);
            return None;
        };
        Some(Gamma { manager, model: Controls::new(), outputs: Vec::new(), live: Vec::new(), kelvin: Arc::new(AtomicU16::new(DAY_KELVIN)) })
    }

    /// An output appeared: it gets the ramp in force at once.
    pub(crate) fn output_added(&mut self, output: &WlOutput, qh: &QueueHandle<App>) {
        let id = output.id().protocol_id();
        if self.outputs.len() < MAX_OUTPUTS && !self.outputs.iter().any(|(i, _)| *i == id) {
            self.outputs.push((id, output.clone()));
        }
        if let Some(step) = self.model.added(id) {
            self.step(step, qh);
        }
    }

    pub(crate) fn output_removed(&mut self, output: &WlOutput) {
        let id = output.id().protocol_id();
        self.outputs.retain(|(i, _)| *i != id);
        if self.model.removed(id).is_some() {
            self.destroy(id);
        }
    }

    /// Puts `kelvin` on every output. At 6500 every control is destroyed; the same temperature
    /// again writes nothing to the controls that hold it.
    pub(crate) fn apply(&mut self, kelvin: u16, qh: &QueueHandle<App>) {
        let before = self.kelvin.swap(kelvin, Ordering::Relaxed);
        for step in self.model.apply(kelvin) {
            self.step(step, qh);
        }
        if rewrites(before, kelvin) {
            for l in &self.live {
                if let Some(table) = l.data.table() {
                    put(&l.control, table);
                }
            }
        }
    }

    /// Every control asked for failed and is still there: another program holds the outputs. One
    /// output that fails (DisplayLink, a virtual output) is skipped and does not count. It ends with
    /// the controls (an unplug, the day), never by itself.
    pub(crate) fn in_use(&self) -> bool {
        all_dead(self.live.iter().map(|l| &*l.data))
    }

    fn step(&mut self, step: Step, qh: &QueueHandle<App>) {
        match step {
            Step::Create(id) => {
                let Some((_, output)) = self.outputs.iter().find(|(i, _)| *i == id) else { return };
                let data = Arc::new(ControlData::new(self.kelvin.clone()));
                let control = self.manager.get_gamma_control(output, qh, data.clone());
                self.live.push(Live { id, control, data });
            }
            Step::Destroy(id) => self.destroy(id),
        }
    }

    /// The night light is switched off for good: every control and the manager are destroyed, which
    /// gives the compositor's own ramp back and frees what the compositor holds for us.
    pub(crate) fn release(mut self) {
        for l in self.live.drain(..) {
            if !l.data.dead.load(Ordering::Relaxed) {
                l.control.destroy();
            }
        }
        self.manager.destroy();
    }

    fn destroy(&mut self, id: u32) {
        let Some(at) = self.live.iter().position(|l| l.id == id) else { return };
        let l = self.live.swap_remove(at);
        if !l.data.dead.load(Ordering::Relaxed) {
            l.control.destroy();
        }
    }
}

/// The tables of `kelvin` in a memfd, read from its start (`MFD_CLOEXEC`: no child inherits it).
fn ramp_file(size: u32, kelvin: u16) -> std::io::Result<File> {
    // SAFETY: a plain syscall with a NUL-terminated name; the descriptor is checked and owned below.
    let fd = unsafe { libc::memfd_create(c"alpheus-gamma".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is a fresh descriptor nothing else owns.
    let mut file = unsafe { File::from_raw_fd(fd) };
    // One channel at a time through a stack buffer: no table of the whole ramp in memory.
    let mut buf = [0_u8; 512];
    for channel in whitepoint(kelvin) {
        for first in (0..size).step_by(buf.len() / 2) {
            let n = (size - first).min(buf.len() as u32 / 2);
            for (k, out) in buf.as_chunks_mut::<2>().0.iter_mut().take(n as usize).enumerate() {
                out.copy_from_slice(&ramp_entry(first + k as u32, size, channel).to_ne_bytes());
            }
            file.write_all(&buf[..n as usize * 2])?;
        }
    }
    file.rewind()?;
    Ok(file)
}

/// Is there at least one control, and has every one carried a `failed`? An output that refuses its
/// control (a virtual or DisplayLink one) is skipped; only when none works is the gamma in use.
fn all_dead<'a>(mut controls: impl Iterator<Item = &'a ControlData>) -> bool {
    let mut any = false;
    controls.all(|c| {
        any = true;
        c.dead.load(Ordering::Relaxed)
    }) && any
}

/// A new temperature has to be written again to the controls that already hold a table; the same
/// one, and the day (nothing held), do not.
fn rewrites(before: u16, now: u16) -> bool {
    now < DAY_KELVIN && before != now
}

/// Gives one control the table `(size, kelvin)`.
fn put(control: &ZwlrGammaControlV1, (size, kelvin): (u32, u16)) {
    match ramp_file(size, kelvin) {
        Ok(file) => control.set_gamma(file.as_fd()),
        Err(_) => log(LOG_WRITE),
    }
}

impl Dispatch<ZwlrGammaControlManagerV1, ()> for App {
    fn event(
        _: &mut App,
        _: &ZwlrGammaControlManagerV1,
        _: <ZwlrGammaControlManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
    }
}

impl Dispatch<ZwlrGammaControlV1, Arc<ControlData>> for App {
    fn event(
        app: &mut App,
        proxy: &ZwlrGammaControlV1,
        event: zwlr_gamma_control_v1::Event,
        data: &Arc<ControlData>,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            zwlr_gamma_control_v1::Event::GammaSize { size } => {
                if let Some(table) = data.size_arrived(size) {
                    put(proxy, table);
                }
            }
            zwlr_gamma_control_v1::Event::Failed => {
                if !data.dead.swap(true, Ordering::Relaxed) {
                    log(LOG_FAILED);
                }
                proxy.destroy();
                // The row may read `in use` now: an open quick panel says so at once.
                app.quick_refresh();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
