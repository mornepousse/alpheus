//! One privacy indicator: the apps holding a device.
//!
//! See: docs/features/privacy.md

/// App names kept per indicator, at most.
pub const MAX_NAMES: usize = 8;

/// One indicator: the apps holding the device, and whether a holder has no name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Indicator {
    /// Sorted, without duplicates, at most `MAX_NAMES`.
    pub names: Vec<String>,
    pub unnamed: bool,
}

impl Indicator {
    pub fn active(&self) -> bool {
        !self.names.is_empty() || self.unnamed
    }

    /// Adds one holder: its name in its sorted place (once), or the unnamed flag.
    pub(crate) fn hold(&mut self, app: Option<&str>) {
        let Some(app) = app else {
            self.unnamed = true;
            return;
        };
        // `binary_search_by` gives `Err(at)` when the name is not there yet, with the place where it
        // belongs. A name that would land past `MAX_NAMES` is dropped.
        if let Err(at) = self.names.binary_search_by(|n| n.as_str().cmp(app))
            && at < MAX_NAMES
        {
            self.names.insert(at, app.to_string());
            self.names.truncate(MAX_NAMES);
        }
    }

    /// The union of both: the names through `hold` (sorted, once, capped), `unnamed` combined with
    /// "or".
    pub fn merged(&self, other: &Indicator) -> Indicator {
        let mut m = self.clone();
        m.unnamed |= other.unnamed;
        for n in &other.names {
            m.hold(Some(n));
        }
        m
    }

    /// The same indicator without the ignored names, which are compared whole and without regard to
    /// case. `unnamed` is kept.
    pub(super) fn without(&self, ignore: &[String]) -> Indicator {
        let mut names = Vec::new();
        for name in &self.names {
            let lowered = name.to_lowercase();
            let mut ignored = false;
            for pattern in ignore {
                if pattern.to_lowercase() == lowered {
                    ignored = true;
                    break;
                }
            }
            if !ignored {
                names.push(name.clone());
            }
        }
        Indicator { names, unnamed: self.unnamed }
    }
}
