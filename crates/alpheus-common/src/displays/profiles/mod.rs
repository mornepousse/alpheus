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

mod file;
pub mod matching;
pub mod plan;
pub mod screen;

use super::geometry::logical_size;
use super::geometry::placed::{Placed, deduce};
use super::geometry::placement::Placement;
use super::output::Output;
use super::scale::Scale;
use file::{FileToml, from_toml, to_toml};
use screen::ProfileScreen;
use std::path::Path;

// Re-exported for the control center's `app/displays/mod.rs`, which names them all: with a line per file its imports
// took it to 809 lines for a ceiling of 800 (`size_ceiling::no_production_file_exceeds_its_ceiling`). Other callers
// name the file.
pub use plan::plan_profile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub screens: Vec<ProfileScreen>,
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
