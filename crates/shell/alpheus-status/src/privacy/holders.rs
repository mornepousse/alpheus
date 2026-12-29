//! `Holders`, what the model does to one indicator: hold an app, merge two, drop the ignored names.

use alpheus_sources::sound::pipewire::capture::hold;
use alpheus_vocab::privacy::indicator::Indicator;

/// What the model does to one indicator: hold an app, merge two, drop the ignored names. The data
/// is the vocabulary's (`privacy::indicator::Indicator`); the rules are here.
pub(crate) trait Holders {
    /// Adds one holder: its name in its sorted place (once), or the unnamed flag.
    fn hold(&mut self, app: Option<&str>);

    /// The union of both: the names through `hold` (sorted, once, capped), `unnamed` combined with
    /// "or".
    fn merged(&self, other: &Indicator) -> Indicator;

    /// The same indicator without the ignored names, which are compared whole and without regard to
    /// case. `unnamed` is kept.
    fn without(&self, ignore: &[String]) -> Indicator;
}

impl Holders for Indicator {
    fn hold(&mut self, app: Option<&str>) {
        hold(self, app);
    }

    fn merged(&self, other: &Indicator) -> Indicator {
        let mut m = self.clone();
        m.unnamed |= other.unnamed;
        for n in &other.names {
            m.hold(Some(n));
        }
        m
    }

    fn without(&self, ignore: &[String]) -> Indicator {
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
