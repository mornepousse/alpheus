//! Shield mode's own state: the model, the configuration, the timer, who waits for a read.
//!
//! Its transitions are in `leaf.rs` and answer `Out`s.
//!
//! Never: run anything but the argv the user configured, log a device, a command or a path, poll, or
//!   create a watch of its own.
//! See: docs/features/shield.md, docs/decisions.md ("A Shield switch succeeds when the flag reaches its
//!   target")

use crate::shell::socket::pending::Pending;
use alpheus_common::exec::argv::Argv;
use alpheus_config::commands::shield_config::ShieldConfig;
use alpheus_shield::shield::state::Shield;
use alpheus_shield::shield::state::reason::Reason;
use alpheus_shield::shield::usb::Parsed;
use alpheus_shield::shield::verbs::refusals::ERR_NOT_CONFIGURED;
use alpheus_shield::shield::verbs::refusals::ERR_SAME;
use alpheus_shield::shield::verbs::refusals::ERR_UNKNOWN;
use alpheus_shield::shield::verbs::verb_ctx::VerbCtx;
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_vocab::shield::shield_ask::ERR_BUSY;
use std::path::Path;
use std::time::Instant;

/// Who asked for a read of the blocked devices; they join the one read in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListFor {
    Detail,
    /// A verb (`status`, `allow`) waits: its connection is in `ShieldApp.waiting`.
    Verb,
}

/// A client kept until the read of the blocked devices ends (at most one per socket connection).
pub(crate) enum Waiter {
    /// `--shield status`: the text goes back.
    Status(Pending),
    /// `--shield allow`: the picker opens for it.
    Picker(Pending),
    /// `shield devices`: the control center's listing goes back.
    Devices(Pending),
}

/// Everything Shield mode keeps on the `App`: the model, the configuration, the timer and who waits
/// for the read of the blocked devices.
pub(crate) struct ShieldApp {
    pub(crate) model: Shield,
    pub(crate) config: ShieldConfig,
    /// Armed only while a switch waits for its flag: the 5 s grace or the 60 s bound.
    timer: DeadlineTimer,
    /// Who waits for the read in flight.
    askers: Vec<ListFor>,
    /// The verbs' clients waiting for that read.
    waiting: Vec<Waiter>,
    /// The last read of the blocked devices, kept only while the quick panel is open (the allow takes
    /// the device's name from it).
    pub(crate) listing: Option<Result<Parsed, Reason>>,
    /// The ids and names of the last listing answered to the control center (at most
    /// `DEVICES_SHOWN`): `shield allow <id>` takes only one of these. Cleared by a failed read.
    known: Vec<(u32, String)>,
}

impl ShieldApp {
    /// None unless `[shield]` is configured.
    pub(crate) fn new(config: &ShieldConfig) -> Option<ShieldApp> {
        if !config.configured() {
            return None;
        }
        Some(ShieldApp {
            model: Shield::default(),
            config: config.clone(),
            timer: DeadlineTimer::new(),
            askers: Vec::new(),
            waiting: Vec::new(),
            listing: None,
            known: Vec::new(),
        })
    }

    /// What the model knows for a verb.
    fn verb_ctx(&self) -> VerbCtx {
        VerbCtx {
            state: self.model.state(),
            action_busy: self.model.action_busy(),
            can_list: self.config.blocked.is_some(),
            can_allow: self.config.allow.is_some(),
        }
    }

    /// The flag file's path.
    pub(crate) fn flag(&self) -> &Path {
        Path::new(&self.config.flag)
    }

    /// The panel closed: no listing is kept.
    pub(crate) fn forget_listing(&mut self) {
        self.listing = None;
    }

    /// Begins the switch to `target` (the other state than the one known): the target, its
    /// generation and the command to run; Err says why not.
    pub(crate) fn begin_switch(&mut self, target: bool) -> Result<(bool, u64, Argv), &'static str> {
        match self.model.state() {
            None => return Err(ERR_UNKNOWN),
            Some(on) if on == target => return Err(ERR_SAME),
            Some(_) => {}
        }
        // Both are set where the Shield exists (`configured`); the model moves only with a command.
        let command = if target { &self.config.on } else { &self.config.off };
        let command = command.clone().ok_or(ERR_NOT_CONFIGURED)?;
        let (target, generation) = self.model.begin_switch(Instant::now()).ok_or(ERR_BUSY)?;
        Ok((target, generation, command))
    }
}

#[cfg(test)]
use alpheus_shield::shield::notice_kind::incoming;

mod leaf;
pub(super) mod out;
pub(super) mod step;

#[cfg(test)]
mod tests;
