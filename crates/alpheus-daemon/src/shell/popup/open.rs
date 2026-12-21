//! Opening a popup: `popup_prepare` makes everything that can fail with nothing torn down, then
//! `popup_show` creates the `xdg_popup` once the host has closed what the ask excludes. `popup_open`
//! is the facade the owners still call: it asks the host and refreshes at once.
//!
//! See: docs/features/bar.md.

use super::*;
use crate::shell::host::{Answer, OpenAsk, PopupAsk, PopupKind};

/// The positioner of a popup placed at `p`.
fn new_positioner(xdg: &XdgShell, p: &Placement) -> Option<XdgPositioner> {
    let positioner = XdgPositioner::new(xdg).ok()?;
    positioner.set_size(p.width, p.height);
    positioner.set_anchor_rect(p.anchor_x, 0, p.anchor_width, p.bar_height);
    positioner.set_anchor(Edge::BottomLeft);
    positioner.set_gravity(Gravity::BottomRight);
    positioner.set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::FlipY | ConstraintAdjustment::ResizeY);
    Some(positioner)
}

/// The shared-memory pool of a popup placed at `p`.
fn popup_pool(app: &App, p: &Placement, scale: i32) -> Option<SlotPool> {
    let bytes = (p.width as usize * scale as usize) * (p.height as usize * scale as usize) * 4;
    match SlotPool::new(bytes.max(4096), &app.shm) {
        Ok(pool) => Some(pool),
        Err(e) => {
            log(&format!("popup: no shared buffer ({word})", word = crate::log::error_word(&e)));
            None
        }
    }
}

/// The xdg popup under `layer`, grabbed with `serial` when there is one. `exclusive` hands the bar
/// the keyboard first (back to None on a failure).
fn create_popup(
    app: &mut App,
    qh: &QueueHandle<App>,
    layer: &LayerSurface,
    positioner: &XdgPositioner,
    exclusive: bool,
    serial: Option<u32>,
) -> Option<Popup> {
    if exclusive {
        // Committed before the popup exists, so the bar's surface holds the
        // keyboard focus while the grab lasts (back to None on close). A keyed popup has no
        // grab to hand it the keyboard: the bar goes Exclusive on every compositor.
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
    }
    let surface = app.compositor.create_surface(qh);
    // Re-borrowed (the closes before took `&mut App`): confirmed non-None by the caller.
    let xdg = app.popup.xdg()?;
    let popup = match Popup::from_surface(None, positioner, qh, surface, xdg) {
        Ok(popup) => popup,
        Err(e) => {
            log(&format!("popup: {word}", word = crate::log::error_word(&e)));
            // Only what was set: on Hyprland nothing was (`exclusive_during_grab`), and a
            // needless commit on the bar is a needless roundtrip of its own.
            if exclusive {
                layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                layer.commit();
            }
            return None;
        }
    };
    // Before the popup's first commit: else invalid_popup_parent.
    layer.get_popup(popup.xdg_popup());
    if let (Some(serial), Some(seat)) = (serial, app.seat.as_ref()) {
        popup.xdg_popup().grab(seat, serial);
    }
    popup.wl_surface().commit();
    Some(popup)
}

/// A grab needs the press that asked for it: with none (a verb, `--popup`), the popup takes the
/// keyboard without one, as `--quick` does.
fn input_without_press(input: Input, pressed: bool) -> Input {
    if input == Input::Grab && !pressed { Input::Keys } else { input }
}

/// What `popup_prepare` made: every part of opening a popup that can fail, kept (in
/// `Popups::prepared`) until the host has closed what the ask excludes and `popup_show` uses it.
pub(super) struct Prepared {
    /// The bar the popup hangs from, an index of `surfaces`.
    bar: usize,
    input: Input,
    serial: Option<u32>,
    scale: i32,
    placement: Placement,
    pool: SlotPool,
    positioner: XdgPositioner,
}

impl App {
    /// The facade of the owners that still open a popup in one call (`// facade:`): asks the host,
    /// runs its refresh, and says whether the popup opened. `input`: `Grab` takes the keyboard and
    /// closes on an outside click (uses `last_press`'s serial); `Keys` takes the keyboard without a
    /// grab (the quick verb); `Tooltip` neither. The frame's margin comes on top of `columns` ×
    /// `rows` cells (`Fonts::frame`). false when the host refused: no bar configured, no shell, no
    /// buffer, a tooltip with the launcher open (the body is dropped), nothing already shown closed.
    // facade:
    pub fn popup_open(&mut self, _qh: &QueueHandle<App>, anchor: Anchor, body: PopupBody, columns: u16, rows: u16, input: Input) -> bool {
        let kind = PopupKind::of(&body);
        self.popup.host_mut().ask_open(OpenAsk::Popup(PopupAsk::new(kind, anchor, (columns, rows), input, body)));
        crate::shell::host::refresh(self);
        self.popup.host_mut().take_answers().iter().any(|a| matches!(a, Answer::Opened(_)))
    }

    /// Every refusal of opening a popup, before anything already shown is torn down: `SlotPool::new`
    /// and `XdgPositioner::new` can fail too, and must refuse here, so a popup that cannot open
    /// closes neither the launcher nor the popup already shown.
    pub(super) fn popup_prepare(&mut self, anchor: &Anchor, (columns, rows): (u16, u16), input: Input) -> Option<Prepared> {
        let input = input_without_press(input, self.last_press.is_some());
        self.popup.xdg()?;
        let bar = self.bar_surface(&anchor.output)?;
        let serial = self.last_press.filter(|_| input == Input::Grab).map(|(serial, _, _)| serial);
        let scale = self.surfaces[bar].scale.max(1);
        let height = self.bar.config.height;
        let advance = self.fonts.advance(scale);
        let frame = self.fonts.frame(scale);
        let size = box_size(columns, rows, advance, height * scale as u32, scale, &frame);
        let placement =
            placement(anchor, size, logical_advance(advance, scale), height).inside(crate::placement::band_offset(self.bar.style));
        let pool = popup_pool(self, &placement, scale)?;
        let positioner = new_positioner(self.popup.xdg()?, &placement)?;
        Some(Prepared { bar, input, serial, scale, placement, pool, positioner })
    }

    /// Creates the popup of the ask being applied from what `popup_prepare` made, and installs it
    /// with the ask's body. false when the compositor's request failed (after the close: the host
    /// answers the ask refused).
    pub(super) fn popup_show(&mut self, qh: &QueueHandle<App>, prepared: Prepared, anchor: Anchor, cells: (u16, u16)) -> bool {
        let Prepared { bar: i, input, serial, scale, placement: p, pool, positioner } = prepared;
        let (grab, keyed) = (input != Input::Tooltip, input == Input::Keys);
        // Closing the launcher or a popup never touches `surfaces`: `i` still points at the bar.
        let Some(layer) = self.surfaces.get(i).map(|s| s.layer.clone()) else { return false };
        let parent = layer.wl_surface().clone();
        let exclusive = grab && (self.popup.exclusive_during_grab() || keyed);
        let Some(popup) = create_popup(self, qh, &layer, &positioner, exclusive, serial) else {
            return false;
        };
        let Some(body) = self.popup.host_mut().take_body() else { return false };
        self.popup.install(OpenPopup {
            anchor,
            body,
            grab,
            parent,
            keyed,
            verb_at: keyed.then(Instant::now),
            popup,
            pool,
            buffers: Vec::new(),
            size: (p.width as u32, p.height as u32),
            cells,
            scale,
            configured: false,
            rows: Boxed::default(),
            last: None,
            token: 0,
            wheel: Wheel::default(),
        });
        true
    }
}
