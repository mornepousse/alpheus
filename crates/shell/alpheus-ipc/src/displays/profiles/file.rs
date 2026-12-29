//! The shape of `displays.toml` and its passage to and from the profiles.

use super::Profile;
use super::screen::ProfileScreen;
use crate::displays::geometry::align::Align;
use crate::displays::geometry::placement::Placement;
use crate::displays::geometry::relation::Relation;
use crate::displays::mode::Mode;
use crate::displays::output::short_from_description;
use crate::displays::scale::Scale;
use serde::{Deserialize, Serialize};

// ── File format ──────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct FileToml {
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

fn default_true() -> bool {
    true
}

fn default_scale() -> f64 {
    1.0
}

pub(super) fn from_toml(f: FileToml) -> Result<Vec<Profile>, String> {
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

pub(super) fn to_toml(profiles: &[Profile]) -> FileToml {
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
