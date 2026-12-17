//! Opening a popup: the refusals first, then the positioner, the launcher and notepad closes, and
//! the `xdg_popup` itself.
//!
//! See: docs/features/bar.md.

use super::*;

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

/// Opening a grabbing popup closes the launcher and the quick notepad (it saves); a tooltip never
/// does, and gives way (false) when either is open.
fn close_launcher_and_notes(app: &mut App, grab: bool) -> bool {
    if app.launcher_is_open() {
        if !grab {
            return false; // a tooltip never closes the launcher
        }
        app.launcher_guarded("popup", |app| app.launcher_close(crate::features::launcher::surface::CloseReason::ClickOutside));
    }
    if app.notes_is_open() {
        if !grab {
            return false;
        }
        app.notes_guarded("popup", |app| app.notes_close(crate::features::launcher::surface::CloseReason::ClickOutside));
    }
    true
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
    let xdg = app.xdg.as_ref()?;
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

impl App {
    /// Closes any open popup (Replaced) and the launcher (which closes with ClickOutside first),
    /// then opens `body` under `anchor`, `columns` × `rows` cells (the frame's margin
    /// comes on top: `Fonts::frame`). `input`: `Grab` takes the keyboard and closes on an outside
    /// click (uses `last_press`'s serial); `Keys` takes the keyboard without a grab (the quick verb);
    /// `Tooltip` neither. false when the output's bar is not configured.
    pub fn popup_open(&mut self, qh: &QueueHandle<App>, anchor: Anchor, body: PopupBody, columns: u16, rows: u16, input: Input) -> bool {
        let input = input_without_press(input, self.last_press.is_some());
        let (grab, keyed) = (input != Input::Tooltip, input == Input::Keys);
        // Every refusal first (moved above the launcher/popup closes below:
        // `SlotPool::new` and `XdgPositioner::new` can fail too, and must refuse here, before
        // anything already shown is torn down): a popup that cannot open closes neither the
        // launcher nor the popup already shown.
        if self.xdg.is_none() {
            return false;
        }
        let Some(i) = self.bar_surface(&anchor.output) else { return false };
        let serial = self.last_press.filter(|_| input == Input::Grab).map(|(serial, _, _)| serial);
        let scale = self.surfaces[i].scale.max(1);
        let height = self.bar.config.height;
        let advance = self.fonts.advance(scale);
        let frame = self.fonts.frame(scale);
        let size = box_size(columns, rows, advance, height * scale as u32, scale, &frame);
        let p = placement(&anchor, size, logical_advance(advance, scale), height).inside(crate::placement::band_offset(self.bar.style));
        let Some(pool) = popup_pool(self, &p, scale) else { return false };
        let Some(xdg) = self.xdg.as_ref() else { return false }; // checked above: never None here
        let Some(positioner) = new_positioner(xdg, &p) else { return false };
        if !close_launcher_and_notes(self, grab) {
            return false;
        }
        if self.popup.is_some() {
            self.popup_close(PopupClose::Replaced);
        }
        // Closing the launcher or a popup never touches `surfaces`: `i` still points at the bar.
        let layer = self.surfaces[i].layer.clone();
        let parent = layer.wl_surface().clone();
        let exclusive = grab && (self.exclusive_during_grab || keyed);
        let Some(popup) = create_popup(self, qh, &layer, &positioner, exclusive, serial) else {
            return false;
        };
        self.popup = Some(OpenPopup {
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
            cells: (columns, rows),
            scale,
            configured: false,
            rows: Boxed::default(),
            last: None,
            token: 0,
            wheel: Wheel::default(),
        });
        if grab {
            self.keyboard_acquire(qh);
        }
        true
    }
}
