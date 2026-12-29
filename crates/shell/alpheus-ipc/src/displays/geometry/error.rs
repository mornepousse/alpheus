//! `GeoError`, a geometry refusal with its reason.

use std::fmt;

/// Geometry refusal, with its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeoError {
    NoScreen,
    TwoOrigins(String, String),
    MissingReference { screen: String, reference: String },
    DisabledReference { screen: String, reference: String },
    Cycle(String),
    Overlap(String, String),
}

impl fmt::Display for GeoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeoError::NoScreen => write!(f, "no active screen"),
            GeoError::TwoOrigins(a, b) => write!(f, "two origins: {a} and {b}"),
            GeoError::MissingReference { screen, reference } => {
                write!(f, "{screen} is placed relative to {reference}, which is missing")
            }
            GeoError::DisabledReference { screen, reference } => {
                write!(f, "{screen} is placed relative to {reference}, which is disabled")
            }
            GeoError::Cycle(s) => write!(f, "circular placement around {s}"),
            GeoError::Overlap(a, b) => write!(f, "{a} and {b} overlap"),
        }
    }
}
