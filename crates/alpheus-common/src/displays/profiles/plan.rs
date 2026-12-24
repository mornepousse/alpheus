//! `ProfilePlan`, the change that applies a profile to the plugged-in outputs.

use super::screen::ProfileScreen;
use super::{Profile, assign};
use crate::displays::active::Active;
use crate::displays::geometry::placement::Placement;
use crate::displays::geometry::{Screen, logical_size, resolve};
use crate::displays::mode::Mode;
use crate::displays::output::{Output, short_from_description, short_names};
use crate::displays::plan::Plan;
use crate::displays::scale::Scale;

/// A profile's plan, and the profile's screens that are not plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilePlan {
    pub plan: Plan,
    /// Short names of the profile's missing screens ("Bravo"), ignored.
    pub absent: Vec<String>,
}

/// The target setting of an enabled output: mode, scale, rotation.
type Setting = Option<(Mode, Scale, u8)>;

/// What `plan_profile` reads while it lays the profile's screens over the plugged-in outputs.
struct Planner<'a> {
    p: &'a Profile,
    outs: &'a [Output],
    /// `Assignment::found`: the output index of each profile screen.
    found: &'a [Option<usize>],
}

impl Planner<'_> {
    /// The profile screen standing for output `i`; its string is the identifier placements refer to.
    fn in_profile(&self, i: usize) -> Option<&ProfileScreen> {
        self.found.iter().position(|f| *f == Some(i)).map(|k| &self.p.screens[k])
    }

    /// A reference names an output by a profile string: the identity, an
    /// older compositor description, even for an output outside the profile.
    /// Several outputs can share it (twins): only the single profile screen
    /// holding that string, through its hint, can say which.
    fn reference_to(&self, r: &str) -> Result<String, String> {
        let outs = self.outs;
        let fits: Vec<usize> = (0..outs.len()).filter(|&i| outs[i].is(r)).collect();
        match fits.as_slice() {
            [one] => Ok(format!("#{one}")),
            _ => {
                let screens = &self.p.screens;
                let named: Vec<usize> = (0..screens.len()).filter(|&k| screens[k].description == r).collect();
                match named.as_slice() {
                    [k] => self.found[*k].map(|i| format!("#{i}")).ok_or_else(|| "two screens look the same".to_string()),
                    _ => Err("two screens look the same".to_string()),
                }
            }
        }
    }

    /// The screen output `i` (`o`, named `label`) becomes, and its target setting (mode, scale,
    /// rotation) when it stays on. `has_origin` is whether a screen already stands at the origin; a
    /// placement whose reference is gone takes it when nothing else does.
    fn screen_of(&self, i: usize, o: &Output, label: &str, has_origin: &mut bool) -> Result<(Screen, Setting), String> {
        // Distinct per output, so twins never share an identifier.
        let id = format!("#{i}");
        let off = Screen { id, label: label.to_string(), enabled: false, size: (0, 0), placement: Placement::Origin };
        Ok(match self.in_profile(i) {
            Some(s) if s.enabled => {
                let mode = s.mode.ok_or_else(|| format!("{label}: missing mode"))?;
                let placement = self.placement_of(s, label, has_origin)?;
                let size = logical_size(mode, s.scale, s.transform);
                (Screen { enabled: true, size, placement, ..off }, Some((mode, s.scale, s.transform)))
            }
            Some(_) => (off, None),
            // Plugged in but missing from the profile: stays where it is.
            None => match &o.active {
                Some(a) => {
                    let size = logical_size(a.mode, a.scale, a.transform);
                    let placement = Placement::Absolute { x: a.x, y: a.y };
                    (Screen { enabled: true, size, placement, ..off }, Some((a.mode, a.scale, a.transform)))
                }
                None => (off, None),
            },
        })
    }

    /// The placement of profile screen `s`: its own, with a reference that is plugged in turned into
    /// an output identifier; one whose reference is missing becomes the origin, or refuses the profile.
    fn placement_of(&self, s: &ProfileScreen, label: &str, has_origin: &mut bool) -> Result<Placement, String> {
        let mut placement = s.placement.clone();
        if let Placement::Relative { reference, .. } = &placement {
            if !self.outs.iter().any(|o| o.is(reference)) {
                if *has_origin {
                    return Err(format!("{label} is placed relative to {}, which is missing", short_from_description(reference)));
                }
                placement = Placement::Origin;
                *has_origin = true;
            } else if let Placement::Relative { relation, align, .. } = placement {
                placement = Placement::Relative { relation, reference: self.reference_to(reference)?, align };
            }
        }
        Ok(placement)
    }
}

/// Computes the application of a profile to the plugged-in outputs. A
/// profile screen that is not plugged in is ignored (and reported); a
/// plugged-in output missing from the profile stays as it is. A placement
/// whose reference is not plugged in becomes the origin if no other one
/// exists, otherwise the profile is refused. Also refused if it would
/// leave no screen active, or if the geometry refuses.
pub fn plan_profile(p: &Profile, outs: &[Output]) -> Result<ProfilePlan, String> {
    let labels = short_names(outs);
    let assignment = assign(p, outs);
    if assignment.has_tie() {
        return Err("two screens look the same".into());
    }
    let found = assignment.found;
    let absent: Vec<String> =
        p.screens.iter().zip(&found).filter(|(_, f)| f.is_none()).map(|(s, _)| short_from_description(&s.description)).collect();
    let planner = Planner { p, outs, found: &found };
    let mut has_origin = (0..outs.len()).filter_map(|i| planner.in_profile(i)).any(|s| s.enabled && s.placement == Placement::Origin);
    let mut screens = Vec::new();
    // Target setting of each enabled output: mode, scale, rotation.
    let mut settings: Vec<Setting> = Vec::new();
    for (i, (o, label)) in outs.iter().zip(&labels).enumerate() {
        let (screen, setting) = planner.screen_of(i, o, label, &mut has_origin)?;
        screens.push(screen);
        settings.push(setting);
    }
    if !screens.iter().any(|s| s.enabled) {
        return Err("this profile would turn off the last active screen".into());
    }
    let pos = resolve(&screens).map_err(|e| e.to_string())?;
    let target: Vec<(String, Option<Active>)> = outs
        .iter()
        .zip(pos.into_iter().zip(settings))
        .map(|(o, (pos, setting))| {
            let active = match (pos, setting) {
                (Some((x, y)), Some((mode, scale, transform))) => Some(Active { mode, x, y, scale, transform }),
                _ => None,
            };
            (o.name.clone(), active)
        })
        .collect();
    Ok(ProfilePlan { plan: Plan::between(outs, &target), absent })
}
