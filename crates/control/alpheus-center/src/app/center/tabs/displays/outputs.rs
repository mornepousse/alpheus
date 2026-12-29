//! The outputs the Displays tab knows, and switching one on or off.

use super::placement::enable_plan;
use crate::app::center::App;
use alpheus_ipc::displays::output::{Output, active_count, short_names};
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::displays::step::Step;
use std::time::Instant;

impl App {
    /// Outputs read so far (empty until something is read).
    pub fn outputs(&self) -> &[Output] {
        match self.data.displays.ready() {
            Some(outputs) => outputs.as_slice(),
            None => &[],
        }
    }

    /// Space on an output: enable it, or disable it (never the last one).
    pub(crate) fn toggle_output(&mut self, name: &str, now: Instant) {
        if self.displays_busy(now) {
            return;
        }
        let outs = self.outputs().to_vec();
        let Some(i) = outs.iter().position(|o| o.name == name) else { return };
        let label = short_names(&outs)[i].clone();
        if outs[i].active.is_some() {
            if active_count(&outs) <= 1 {
                let msg = format!("Can't disable {label}: last active screen");
                self.toast(msg, true, now);
                return;
            }
            let plan = Plan { steps: vec![Step { output: name.to_string(), active: None }] };
            self.start_trial(format!("{label} disabled"), plan, Vec::new(), now);
        } else {
            match enable_plan(&outs, i) {
                Ok(plan) => self.start_trial(format!("{label} enabled"), plan, Vec::new(), now),
                Err(e) => self.toast(format!("{label}: {e}"), true, now),
            }
        }
    }
}
