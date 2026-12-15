//! The only file that speaks `zwlr_gamma_control_manager_v1`: one gamma control per output, held
//! only while the screen is warm. At day (6500 K) every control is destroyed, which gives the
//! compositor's own ramp back; the manager is bound only with `[auto] night_light`. A control that
//! fails (another gamma client holds the output) is left alone until the day, and `in_use` says so.
//!
//! Never: hold a control by day; write a table to a control whose size is not known yet; bind the
//! manager without the key; keep an unbounded list of outputs; name an output's make or model.
//! See: docs/decisions.md ("Night light writes gamma, from one file"), docs/features/auto.md

use super::fill_ramp;
use crate::log::write as log;
use crate::wayland::App;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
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

/// The day's temperature: no control is held at it.
const DAY_KELVIN: u16 = 6500;
/// Outputs followed; a screen farm past it is left as it is.
const MAX_OUTPUTS: usize = 16;
/// The largest gamma size written (compositors give 256 to 4096).
const MAX_SIZE: u32 = 65_536;

const LOG_ABSENT: &str = "night light: the compositor offers no gamma control";
const LOG_IN_USE: &str = "night light: another program holds the gamma of an output";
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
    failed: Arc<AtomicBool>,
}

struct Live {
    id: u32,
    control: ZwlrGammaControlV1,
    data: Arc<ControlData>,
}

/// The night light's gamma: the manager and the controls it holds.
pub struct Gamma {
    manager: ZwlrGammaControlManagerV1,
    model: Controls,
    outputs: Vec<(u32, WlOutput)>,
    live: Vec<Live>,
    kelvin: Arc<AtomicU16>,
    failed: Arc<AtomicBool>,
}

impl Gamma {
    /// Binds the manager; None, and a fixed line, when the compositor has none.
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<App>) -> Option<Gamma> {
        let Ok(manager) = globals.bind::<ZwlrGammaControlManagerV1, _, _>(qh, 1..=1, ()) else {
            log(LOG_ABSENT);
            return None;
        };
        Some(Gamma {
            manager,
            model: Controls::new(),
            outputs: Vec::new(),
            live: Vec::new(),
            kelvin: Arc::new(AtomicU16::new(DAY_KELVIN)),
            failed: Arc::new(AtomicBool::new(false)),
        })
    }

    /// An output appeared: it gets the ramp in force at once.
    pub fn output_added(&mut self, output: &WlOutput, qh: &QueueHandle<App>) {
        let id = output.id().protocol_id();
        if self.outputs.len() < MAX_OUTPUTS && !self.outputs.iter().any(|(i, _)| *i == id) {
            self.outputs.push((id, output.clone()));
        }
        if let Some(step) = self.model.added(id) {
            self.step(step, qh);
        }
    }

    pub fn output_removed(&mut self, output: &WlOutput) {
        let id = output.id().protocol_id();
        self.outputs.retain(|(i, _)| *i != id);
        if self.model.removed(id).is_some() {
            self.destroy(id);
        }
    }

    /// Puts `kelvin` on every output. At 6500 every control is destroyed.
    pub fn apply(&mut self, kelvin: u16, qh: &QueueHandle<App>) {
        self.kelvin.store(kelvin, Ordering::Relaxed);
        if kelvin >= DAY_KELVIN {
            self.failed.store(false, Ordering::Relaxed);
        }
        for step in self.model.apply(kelvin) {
            self.step(step, qh);
        }
        if kelvin < DAY_KELVIN {
            for l in &self.live {
                send(&l.control, &l.data);
            }
        }
    }

    /// Another gamma client holds an output: true after a `failed` event, until the day.
    pub fn in_use(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    fn step(&mut self, step: Step, qh: &QueueHandle<App>) {
        match step {
            Step::Create(id) => {
                let Some((_, output)) = self.outputs.iter().find(|(i, _)| *i == id) else { return };
                let data = Arc::new(ControlData {
                    size: AtomicU32::new(0),
                    dead: AtomicBool::new(false),
                    kelvin: self.kelvin.clone(),
                    failed: self.failed.clone(),
                });
                let control = self.manager.get_gamma_control(output, qh, data.clone());
                self.live.push(Live { id, control, data });
            }
            Step::Destroy(id) => self.destroy(id),
        }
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
    let bytes: Vec<u8> = fill_ramp(size, kelvin).into_iter().flat_map(u16::to_ne_bytes).collect();
    file.write_all(&bytes)?;

    file.rewind()?;
    Ok(file)
}

/// Writes the ramp in force to one control, once its size is known.
fn send(control: &ZwlrGammaControlV1, data: &ControlData) {
    let size = data.size.load(Ordering::Relaxed);
    let kelvin = data.kelvin.load(Ordering::Relaxed);
    if data.dead.load(Ordering::Relaxed) || !(2..=MAX_SIZE).contains(&size) || kelvin >= DAY_KELVIN {
        return;
    }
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
        _: &mut App,
        proxy: &ZwlrGammaControlV1,
        event: zwlr_gamma_control_v1::Event,
        data: &Arc<ControlData>,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            zwlr_gamma_control_v1::Event::GammaSize { size } => {
                data.size.store(size, Ordering::Relaxed);
                send(proxy, data);
            }
            zwlr_gamma_control_v1::Event::Failed => {
                if !data.failed.swap(true, Ordering::Relaxed) {
                    log(LOG_IN_USE);
                }
                data.dead.store(true, Ordering::Relaxed);
                proxy.destroy();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
