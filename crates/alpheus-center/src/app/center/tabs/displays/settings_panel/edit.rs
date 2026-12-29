//! Editing the open settings panel: moving between fields, changing a value, the mode search, Apply.

use crate::app::center::App;
use crate::app::center::tabs::displays::placement::{panel_fields, wrap};
use crate::app::center::tabs::displays::{Panel, PanelField, PlaceChoice};
use crate::state::overlay::Overlay;
use alpheus_ipc::displays::geometry::align::Align;
use alpheus_ipc::displays::geometry::relation::Relation;
use alpheus_ipc::displays::output::short_names;
use std::time::Instant;

impl App {
    /// The open panel, if the open box is one.
    fn panel_mut(&mut self) -> Option<&mut Panel> {
        match &mut self.overlay {
            Overlay::Panel(p) => Some(p),
            _ => None,
        }
    }

    /// Previous field (`dir` < 0) or next.
    pub(crate) fn panel_move(&mut self, dir: i32) {
        if let Some(p) = self.panel_mut() {
            let fields = panel_fields(p);
            let k = fields.iter().position(|f| *f == p.field).unwrap_or(0) as i32;
            p.field = fields[(k + dir).clamp(0, fields.len() as i32 - 1) as usize];
        }
    }

    /// Changes the focused field's value (←/→, -/+).
    pub(crate) fn panel_step(&mut self, dir: i32) {
        let Overlay::Panel(p) = &self.overlay else { return };
        let mut p = p.clone();
        match p.field {
            PanelField::Mode => {
                let modes = self.panel_modes(&p);
                let k = match modes.iter().position(|m| *m == p.mode) {
                    Some(k) => (k as i32 + dir).clamp(0, modes.len() as i32 - 1) as usize,
                    None => 0,
                };
                if let Some(m) = modes.get(k) {
                    p.mode = *m;
                }
            }
            PanelField::Scale => p.scale = p.scale.step(dir),
            PanelField::Rotation => p.transform = wrap(usize::from(p.transform % 4), dir, 4) as u8,
            PanelField::Place => {
                let mut choices: Vec<PlaceChoice> = p.free.map(|_| PlaceChoice::Free).into_iter().collect();
                choices.push(PlaceChoice::Origin);
                choices.extend(Relation::ALL.map(PlaceChoice::Rel));
                let k = choices.iter().position(|c| *c == p.place).unwrap_or(0);
                p.place = choices[wrap(k, dir, choices.len())];
                if matches!(p.place, PlaceChoice::Rel(_)) && p.reference.is_none() {
                    p.reference = self.panel_references(&p).first().cloned();
                }
            }
            PanelField::Reference => {
                let refs = self.panel_references(&p);
                if !refs.is_empty() {
                    // A reference that is not in the list (or none yet) starts from the first.
                    let k = match &p.reference {
                        Some(current) => refs.iter().position(|x| x == current).unwrap_or(0),
                        None => 0,
                    };
                    p.reference = Some(refs[wrap(k, dir, refs.len())].clone());
                }
            }
            PanelField::Align => {
                let k = Align::ALL.iter().position(|a| *a == p.align).unwrap_or(0);
                p.align = Align::ALL[wrap(k, dir, 3)];
            }
            PanelField::Cancel | PanelField::Apply => {
                p.field = if dir < 0 { PanelField::Cancel } else { PanelField::Apply };
            }
        }
        self.overlay = Overlay::Panel(p);
    }

    /// Mode search: the text changes, the mode follows the first match.
    pub(crate) fn panel_query(&mut self, edit: impl FnOnce(&mut String)) {
        let Overlay::Panel(p) = &self.overlay else { return };
        let mut p = p.clone();
        let mut q = p.query.take().unwrap_or_default();
        edit(&mut q);
        p.query = Some(q);
        let modes = self.panel_modes(&p);
        if !modes.contains(&p.mode)
            && let Some(m) = modes.first()
        {
            p.mode = *m;
        }
        self.overlay = Overlay::Panel(p);
    }

    /// Enter in the panel: Cancel closes, Apply sends, any other field
    /// moves to Apply.
    pub(crate) fn panel_enter(&mut self, now: Instant) {
        let Overlay::Panel(p) = &self.overlay else { return };
        match p.field {
            PanelField::Cancel => self.overlay = Overlay::None,
            PanelField::Apply => self.panel_apply(now),
            _ => {
                if let Some(p) = self.panel_mut() {
                    p.field = PanelField::Apply;
                }
            }
        }
    }

    /// Apply in the panel: starts a trial of the draft's plan, or says why the draft is refused.
    pub(crate) fn panel_apply(&mut self, now: Instant) {
        let Overlay::Panel(p) = &self.overlay else { return };
        let p = p.clone();
        match self.panel_preview(&p) {
            Ok(plan) => {
                self.overlay = Overlay::None;
                let outs = self.outputs();
                let labels = short_names(outs);
                let label = match outs.iter().position(|o| o.name == p.output) {
                    Some(i) => labels[i].clone(),
                    None => p.output.clone(),
                };
                self.start_trial(format!("Adjusting {label}"), plan, Vec::new(), now);
            }
            Err(e) => self.toast(format!("Displays: {e}"), true, now),
        }
    }
}
