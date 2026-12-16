//! Display profiles: ~/.config/alpheus/displays.toml. Screens are
//! identified there by their identity (stable from one plug-in to
//! another, unlike the connector), with the connector kept as an optional
//! hint for identical screens. Absent file: no profile, no message;
//! invalid file: no profile + a warning (like config.toml).
//!
//! Never:
//! - call anything: the daemon reads the screens and applies a configuration, and these only
//!   compute (`the_daemon_only_reads_from_the_compositor` holds the one place that writes);
//! - identify a screen by its connector: it is matched by its identity, which survives a replug
//!   (docs/decisions.md, "A DisplayLink screen is told from the DRM directory, once per screen
//!   name").
//!
//! See: docs/features/displays.md, docs/features/control-center.md (the Displays tab).

use super::geometry::{Align, Placed, Placement, Relation, Screen, deduce, logical_size, resolve};
use super::{Active, Mode, Output, Plan, Scale, short_from_description, short_names};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileScreen {
    /// Identity (or an older compositor description): see `Output::is`.
    pub description: String,
    /// Connector hint, only to tell identical screens apart.
    pub connector: Option<String>,
    pub enabled: bool,
    /// Required for an active screen.
    pub mode: Option<Mode>,
    pub scale: Scale,
    /// Rotation 0-7 (`wl_output_transform`).
    pub transform: u8,
    pub placement: Placement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub screens: Vec<ProfileScreen>,
}

// ── File format ──────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct FileToml {
    #[serde(default)]
    profile: Vec<ProfileToml>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileToml {
    name: String,
    #[serde(default)]
    display: Vec<DisplayToml>,
}

fn default_true() -> bool {
    true
}
fn default_scale() -> f64 {
    1.0
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DisplayToml {
    description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    connector: Option<String>,
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    #[serde(default = "default_scale")]
    scale: f64,
    #[serde(default)]
    rotation: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    placement: Option<PlacementToml>,
}

/// `{ relation, reference, align }` or `{ x, y }` (absolute coordinates).
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum PlacementToml {
    Relative(RelativeToml),
    Absolute(AbsoluteToml),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RelativeToml {
    relation: Relation,
    reference: String,
    #[serde(default)]
    align: Align,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AbsoluteToml {
    x: i32,
    y: i32,
}

fn from_toml(f: FileToml) -> Result<Vec<Profile>, String> {
    f.profile
        .into_iter()
        .map(|p| {
            let screens = p
                .display
                .into_iter()
                .map(|e| {
                    let ctx = |m: String| format!("profile `{}`, {}: {m}", p.name, short_from_description(&e.description));
                    let mode = match &e.mode {
                        None => None,
                        Some(s) => Some(Mode::parse(s).ok_or_else(|| ctx(format!("unreadable mode `{s}`")))?),
                    };
                    if e.enabled && mode.is_none() {
                        return Err(ctx("missing mode".into()));
                    }
                    let scale = Scale::from_f64(e.scale).ok_or_else(|| ctx(format!("invalid scale {}", e.scale)))?;
                    if e.rotation > 7 {
                        return Err(ctx(format!("invalid rotation {} (0 to 7)", e.rotation)));
                    }
                    let placement = match e.placement {
                        None => Placement::Origin,
                        Some(PlacementToml::Relative(r)) => {
                            Placement::Relative { relation: r.relation, reference: r.reference, align: r.align }
                        }
                        Some(PlacementToml::Absolute(a)) => Placement::Absolute { x: a.x, y: a.y },
                    };
                    Ok(ProfileScreen {
                        description: e.description,
                        connector: e.connector,
                        enabled: e.enabled,
                        mode,
                        scale,
                        transform: e.rotation,
                        placement,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Profile { name: p.name, screens })
        })
        .collect()
}

fn to_toml(profiles: &[Profile]) -> FileToml {
    FileToml {
        profile: profiles
            .iter()
            .map(|p| ProfileToml {
                name: p.name.clone(),
                display: p
                    .screens
                    .iter()
                    .map(|s| DisplayToml {
                        description: s.description.clone(),
                        connector: s.connector.clone(),
                        enabled: s.enabled,
                        mode: s.mode.map(|m| m.to_string()),
                        scale: s.scale.as_f64(),
                        rotation: s.transform,
                        placement: match &s.placement {
                            Placement::Origin => None,
                            Placement::Relative { relation, reference, align } => Some(PlacementToml::Relative(RelativeToml {
                                relation: *relation,
                                reference: reference.clone(),
                                align: *align,
                            })),
                            Placement::Absolute { x, y } => Some(PlacementToml::Absolute(AbsoluteToml { x: *x, y: *y })),
                        },
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Parses the content of displays.toml; the error is the reason.
pub fn parse(text: &str) -> Result<Vec<Profile>, String> {
    toml::from_str::<FileToml>(text).map_err(|e| e.message().to_string()).and_then(from_toml)
}

/// Absent → no profile, no message; unreadable or invalid → no profile +
/// a message for the status line.
pub fn load(path: &Path) -> (Vec<Profile>, Option<String>) {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Vec::new(), None),
        Err(e) => (Vec::new(), Some(format!("displays.toml unreadable: {e}"))),
        Ok(s) => match parse(&s) {
            Ok(p) => (p, None),
            Err(e) => (Vec::new(), Some(format!("invalid displays.toml: {e}"))),
        },
    }
}

/// Writes every profile (directory created if needed; file replaced in one
/// go, never half-written).
pub fn save(path: &Path, profiles: &[Profile]) -> Result<(), String> {
    let body = toml::to_string(&to_toml(profiles)).map_err(|e| e.to_string())?;
    let text = format!("# alpheus's display profiles (Displays tab), editable by hand.\n\n{body}");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Screens as laid out by Hyprland's report (logical size), for inference.
pub fn placed(outs: &[Output]) -> Vec<Placed> {
    outs.iter()
        .map(|o| match &o.active {
            Some(a) => {
                Placed { id: o.description.clone(), enabled: true, x: a.x, y: a.y, size: logical_size(a.mode, a.scale, a.transform) }
            }
            None => Placed { id: o.description.clone(), enabled: false, x: 0, y: 0, size: (0, 0) },
        })
        .collect()
}

/// "Save the current layout": a profile that reproduces the current state.
pub fn from_outputs(name: &str, outs: &[Output]) -> Profile {
    let placements = deduce(&placed(outs), None, None);
    let screens = outs
        .iter()
        .zip(placements)
        .map(|(o, placement)| match &o.active {
            Some(a) => ProfileScreen {
                description: o.description.clone(),
                connector: Some(o.name.clone()),
                enabled: true,
                mode: Some(a.mode),
                scale: a.scale,
                transform: a.transform,
                placement,
            },
            None => ProfileScreen {
                description: o.description.clone(),
                connector: Some(o.name.clone()),
                enabled: false,
                mode: None,
                scale: Scale::ONE,
                transform: 0,
                placement: Placement::Origin,
            },
        })
        .collect();
    Profile { name: name.to_string(), screens }
}

/// How a profile's screens map onto the plugged-in outputs.
struct Assignment {
    /// One entry per profile screen: the output index, `None` when absent
    /// or when the screen is `tied`.
    found: Vec<Option<usize>>,
    /// The screen fits several outputs and its connector hint cannot choose
    /// (identical screens): it is satisfied, but never guessed.
    tied: Vec<bool>,
}

impl Assignment {
    fn has_tie(&self) -> bool {
        self.tied.contains(&true)
    }

    /// Every screen is plugged in (a tied one counts, its outputs being free).
    fn complete(&self) -> bool {
        self.found.iter().zip(&self.tied).all(|(f, t)| f.is_some() || *t)
    }
}

/// Resolves each screen to an output by `Output::is`; when several outputs
/// satisfy it (identical screens), the connector hint picks the one it
/// names, otherwise the screen is tied (never a guess), and the others keep
/// resolving. An output already taken is not offered again. Screens are
/// taken in file order, so a tie can persist where a later hint would have
/// settled it: conservative, never a swap.
fn assign(p: &Profile, outs: &[Output]) -> Assignment {
    let mut taken = vec![false; outs.len()];
    let mut found = Vec::with_capacity(p.screens.len());
    let mut tied = vec![false; p.screens.len()];
    for (k, s) in p.screens.iter().enumerate() {
        let fits: Vec<usize> = (0..outs.len()).filter(|&i| !taken[i] && outs[i].is(&s.description)).collect();
        let pick = match fits.as_slice() {
            [] => None,
            [one] => Some(*one),
            _ => {
                let hinted: Vec<usize> = fits.iter().copied().filter(|&i| s.connector.as_deref() == Some(outs[i].name.as_str())).collect();
                match hinted.as_slice() {
                    [one] => Some(*one),
                    _ => {
                        tied[k] = true;
                        None
                    }
                }
            }
        };
        if let Some(i) = pick {
            taken[i] = true;
        }
        found.push(pick);
    }
    // A tied screen whose outputs the later screens took is not satisfiable.
    for (k, s) in p.screens.iter().enumerate() {
        if tied[k] && !(0..outs.len()).any(|i| !taken[i] && outs[i].is(&s.description)) {
            tied[k] = false;
        }
    }
    Assignment { found, tied }
}

/// Result of looking for the profile that fits the plugged-in screens.
#[derive(Debug, PartialEq, Eq)]
pub enum ProfileMatch<'p> {
    Matches(&'p Profile),
    /// The first otherwise-matching profile has two screens that look the
    /// same and no hint to tell them apart: nothing is applied.
    Ambiguous,
    NoMatch,
}

/// The first profile (file order) whose screens map one to one onto `outs`.
pub fn match_profile<'p>(profiles: &'p [Profile], outs: &[Output]) -> ProfileMatch<'p> {
    for p in profiles {
        if p.screens.len() != outs.len() {
            continue;
        }
        let a = assign(p, outs);
        if a.complete() {
            return if a.has_tie() { ProfileMatch::Ambiguous } else { ProfileMatch::Matches(p) };
        }
    }
    ProfileMatch::NoMatch
}

/// A profile's plan, and the profile's screens that are not plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilePlan {
    pub plan: Plan,
    /// Short names of the profile's missing screens ("Bravo"), ignored.
    pub absent: Vec<String>,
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

#[cfg(test)]
mod tests;
