//! Automatic power saving: on battery at or under a threshold, the power-saver profile and a
//! dimmer screen, once; both back when the charger comes. Pure: the glue reads and runs.
//!
//! Never: touch what the user changed by hand since (a profile chosen after ours, a brightness
//! moved after ours); fire again before the charger came back; act on a charge it cannot read.
//! See: docs/features/auto.md

use alpheus_sources::backlight::BRIGHTNESS_MIN;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_vocab::vocab::{Battery, Charge};

/// What a battery reading makes the glue do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerActs {
    pub profile: Option<Profile>,
    /// The device and the level to set.
    pub brightness: Option<(String, u8)>,
    /// The battery percent for the bubble: on the edge only, and only when something was done.
    pub saving: Option<u8>,
}

/// What alpheus changed, kept to undo it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Saved {
    /// The profile before ours; None: not touched.
    profile: Option<Profile>,
    /// Ours is ordered and its echo was not read yet.
    awaiting_echo: bool,
    /// Another profile was read after the echo: the user's.
    profile_is_the_users: bool,
    /// Device, the level before, the level set.
    brightness: Option<(String, u8, u8)>,
}

pub struct PowerSaver {
    threshold: u8,
    step: u8,
    /// The percent one step of the backlight's own scale is worth: a level read back within it of
    /// the one set is still ours. 0: exact.
    quantum: u8,
    armed: bool,
    saved: Option<Saved>,
}

impl PowerSaver {
    pub fn new(threshold: u8, step: u8) -> PowerSaver {
        PowerSaver { threshold, step, quantum: 0, armed: true, saved: None }
    }

    /// The threshold the control center chose: what was done at the old one stays to be undone.
    pub fn set_threshold(&mut self, threshold: u8) {
        self.threshold = threshold;
    }

    pub fn threshold(&self) -> u8 {
        self.threshold
    }

    /// A battery reading (None: no battery) and whether any line power is online, with the profile
    /// state and the backlight level as read just now. A charge that is `Unknown` while the mains is
    /// online counts as mains; with the mains absent or unknown it does nothing.
    pub fn battery(
        &mut self,
        b: Option<Battery>,
        on_mains: Option<bool>,
        profile: &ProfileState,
        brightness: Option<(String, u8)>,
    ) -> PowerActs {
        let Some(Battery { percent, charge }) = b else { return PowerActs::default() };
        match charge {
            Charge::Discharging if self.armed && percent <= self.threshold => self.edge(percent, profile, brightness),
            Charge::Charging | Charge::Full | Charge::PendingCharge => self.mains(profile, brightness),
            Charge::Unknown if on_mains == Some(true) => self.mains(profile, brightness),
            _ => PowerActs::default(),
        }
    }

    /// The quantum of the backlight read with the next reading (`backlight::named_reading`).
    pub fn quantum(&mut self, quantum: u8) {
        self.quantum = quantum;
    }

    /// Whether the backlight matters for this reading: an edge would dim it, or a dimmed one waits
    /// for the mains. Nothing else needs the file read.
    pub fn wants_brightness(&self, b: Option<Battery>) -> bool {
        let edge = self.armed && b.is_some_and(|b| b.charge == Charge::Discharging && b.percent <= self.threshold);
        edge || self.saved.as_ref().is_some_and(|s| s.brightness.is_some())
    }

    /// The active profile as the daemon reports it, each time it changes.
    pub fn profile(&mut self, active: Option<Profile>) {
        let Some(saved) = self.saved.as_mut().filter(|s| s.profile.is_some()) else { return };
        match active {
            Some(Profile::PowerSaver) => saved.awaiting_echo = false,
            Some(_) if !saved.awaiting_echo => saved.profile_is_the_users = true,
            _ => {}
        }
    }

    fn edge(&mut self, percent: u8, profile: &ProfileState, brightness: Option<(String, u8)>) -> PowerActs {
        self.armed = false;
        let mut saved = Saved { profile: None, awaiting_echo: false, profile_is_the_users: false, brightness: None };
        let mut acts = PowerActs::default();
        match profile.active {
            Some(active) if active != Profile::PowerSaver && profile.offered.contains(&Profile::PowerSaver) => {
                saved.profile = Some(active);
                saved.awaiting_echo = true;
                acts.profile = Some(Profile::PowerSaver);
            }
            _ => {}
        }
        if let Some((device, now)) = brightness.filter(|(_, now)| *now > BRIGHTNESS_MIN) {
            let set = now.saturating_sub(self.step).max(BRIGHTNESS_MIN);
            saved.brightness = Some((device.clone(), now, set));
            acts.brightness = Some((device, set));
        }
        if acts.profile.is_some() || acts.brightness.is_some() {
            acts.saving = Some(percent);
        }
        self.saved = Some(saved);
        acts
    }

    fn mains(&mut self, profile: &ProfileState, brightness: Option<(String, u8)>) -> PowerActs {
        self.armed = true;
        let Some(saved) = self.saved.take() else { return PowerActs::default() };
        let mut acts = PowerActs::default();
        if let Some(before) = saved.profile
            && profile.active == Some(Profile::PowerSaver)
            && !saved.profile_is_the_users
        {
            acts.profile = Some(before);
        }
        if let (Some((device, before, set)), Some((_, now))) = (saved.brightness, brightness)
            && now.abs_diff(set) <= self.quantum
        {
            acts.brightness = Some((device, before));
        }
        acts
    }
}

#[cfg(test)]
mod tests;
