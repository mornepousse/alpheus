//! `Plan`, a change of the outputs described step by step.

use super::active::Active;
use super::output::Output;
use super::step::Step;

/// A change of the outputs, described step by step (previews, the Keep
/// box's list of what changes); the daemon applies it as one configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub steps: Vec<Step>,
}

impl Plan {
    /// Steps to go from `current` to the `target` settings (by output
    /// name): only the outputs that change; an unknown output is ignored.
    pub fn between(current: &[Output], target: &[(String, Option<Active>)]) -> Plan {
        let steps = target
            .iter()
            .filter(|(name, t)| current.iter().any(|o| o.name == *name && o.active != *t))
            .map(|(name, t)| Step { output: name.clone(), active: t.clone() })
            .collect();
        ordered(steps)
    }

    pub fn touches(&self, output: &str) -> bool {
        self.steps.iter().any(|s| s.output == output)
    }
}

/// Activations first, deactivations after, as the Keep box lists them.
fn ordered(mut steps: Vec<Step>) -> Plan {
    steps.sort_by_key(|s| s.active.is_none()); // stable sort: order is kept
    Plan { steps }
}
