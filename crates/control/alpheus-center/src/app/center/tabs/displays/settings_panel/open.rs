//! Opening the settings panel of an output, the modes and references it offers, and its draft's plan.

use crate::app::center::App;
use crate::app::center::tabs::displays::placement::{kept_in_place, rightmost, targets};
use crate::app::center::tabs::displays::{Panel, PanelField, PlaceChoice};
use crate::state::overlay::Overlay;
use alpheus_ipc::displays::geometry::align::Align;
use alpheus_ipc::displays::geometry::error::GeoError;
use alpheus_ipc::displays::geometry::placed::deduce;
use alpheus_ipc::displays::geometry::placement::Placement;
use alpheus_ipc::displays::geometry::relation::Relation;
use alpheus_ipc::displays::geometry::{Screen, logical_size, resolve};
use alpheus_ipc::displays::mode::Mode;
use alpheus_ipc::displays::output::short_names;
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::displays::profiles::placed;
use alpheus_ipc::displays::scale::Scale;
use std::time::Instant;

impl App {
    /// Opens the settings panel of output `name`, filled with what the output has now (its mode,
    /// scale, rotation and placement), or with its first mode and a place to the right of the
    /// rightmost screen when it is off. Refused while a change is in progress.
    pub(crate) fn open_panel(&mut self, name: &str, now: Instant) {
        if self.displays_busy(now) {
            return;
        }
        let outs = self.outputs().to_vec();
        let Some(i) = outs.iter().position(|o| o.name == name) else { return };
        let o = &outs[i];
        let (mode, scale, transform) = match (&o.active, o.modes.first()) {
            (Some(a), _) => (a.mode, a.scale, a.transform),
            (None, Some(m)) => (*m, Scale::ONE, 0),
            (None, None) => {
                let msg = format!("{}: no known mode", short_names(&outs)[i]);
                self.toast(msg, true, now);
                return;
            }
        };
        let mut p = Panel {
            output: name.to_string(),
            field: PanelField::Mode,
            mode,
            scale,
            transform,
            place: PlaceChoice::Origin,
            reference: None,
            align: Align::Start,
            free: None,
            query: None,
        };
        if o.active.is_some() {
            match &deduce(&placed(&outs), None, None)[i] {
                Placement::Origin => {}
                Placement::Relative { relation, reference, align } => {
                    p.place = PlaceChoice::Rel(*relation);
                    p.reference = Some(reference.clone());
                    p.align = *align;
                }
                Placement::Absolute { x, y } => {
                    p.place = PlaceChoice::Free;
                    p.free = Some((*x, *y));
                }
            }
        } else if let Some(j) = rightmost(&outs, i) {
            // Off: offered to the right of the rightmost screen.
            p.place = PlaceChoice::Rel(Relation::RightOf);
            p.reference = Some(outs[j].description.clone());
        }
        self.overlay = Overlay::Panel(p);
    }

    /// Offered modes: the output's own, filtered by the search.
    pub fn panel_modes(&self, p: &Panel) -> Vec<Mode> {
        let Some(o) = self.outputs().iter().find(|o| o.name == p.output) else { return Vec::new() };
        let mut modes = o.modes.clone();
        if !modes.contains(&p.mode) {
            modes.insert(0, p.mode);
        }
        // Substring match, not fuzzy search: "1280" must not find "1920x1080".
        let q = p.query.as_deref().unwrap_or("").trim().replace('×', "x");
        modes.into_iter().filter(|m| m.to_string().contains(&q)).collect()
    }

    /// Possible references: the other enabled screens (descriptions).
    pub fn panel_references(&self, p: &Panel) -> Vec<String> {
        self.outputs().iter().filter(|o| o.name != p.output && o.active.is_some()).map(|o| o.description.clone()).collect()
    }

    /// The draft's plan, or the reason it's refused (Apply greyed out).
    pub fn panel_preview(&self, p: &Panel) -> Result<Plan, String> {
        let outs = self.outputs();
        let i = outs.iter().position(|o| o.name == p.output).ok_or("output unplugged")?;
        let labels = short_names(outs);
        let current = placed(outs);
        let own = match p.place {
            PlaceChoice::Origin => Placement::Origin,
            PlaceChoice::Free => {
                let (x, y) = p.free.ok_or("unknown position")?;
                Placement::Absolute { x, y }
            }
            PlaceChoice::Rel(relation) => {
                Placement::Relative { relation, reference: p.reference.clone().ok_or("choose a reference screen")?, align: p.align }
            }
        };
        let size = logical_size(p.mode, p.scale, p.transform);
        let screens = |placements: Vec<Placement>| -> Vec<Screen> {
            outs.iter()
                .enumerate()
                .zip(placements)
                .map(|((j, o), pl)| Screen {
                    id: o.description.clone(),
                    label: labels[j].clone(),
                    enabled: j == i || o.active.is_some(),
                    size: if j == i { size } else { current[j].size },
                    placement: if j == i { own.clone() } else { pl },
                })
                .collect()
        };
        let solve = |sc: Vec<Screen>| resolve(&sc).map(|pos| (sc, pos));
        let (sc, pos) = if p.place == PlaceChoice::Origin {
            let mut placements = deduce(&current, Some(i), None);
            if outs[i].active.is_none() {
                // Off: the old origin keeps its place (0, 0).
                for (j, pl) in placements.iter_mut().enumerate() {
                    if j != i && *pl == Placement::Origin {
                        *pl = Placement::Absolute { x: 0, y: 0 };
                    }
                }
            }
            solve(screens(placements))
        } else {
            match solve(screens(deduce(&current, None, None))) {
                // The others depended on this screen: they keep their place.
                Err(GeoError::Cycle(_)) => solve(screens(deduce(&current, None, Some(i)))),
                r => r,
            }
        }
        .map_err(|e| e.to_string())?;
        let pos = kept_in_place(outs, &sc, pos, i);
        let plan = Plan::between(outs, &targets(outs, pos, i, (p.mode, p.scale, p.transform)));
        if plan.steps.is_empty() { Err("no change".into()) } else { Ok(plan) }
    }
}
