//! The steps of `launcher_open` and of an activation: the output the box opens on, its geometry, scrims and
//! layer surface, a pool that failed, the run of the selected row.
//!
//! See: docs/features/launcher.md

use super::*;

/// The pool could not be allocated: logged, the client told, then the model and the arena freed in
/// the order `pool_failure_order` pins.
pub(super) fn launcher_pool_failed(e: &smithay_client_toolkit::shm::CreatePoolError, reply: Option<Pending>, model: Launcher) {
    log(&format!("launcher: no shared buffer ({word}), not opened", word = crate::log::error_word(e)));
    let message = format!("the launcher could not open: {e}");
    pool_failure_order(
        || {
            if let Some(p) = reply {
                p.reply(&Reply::Error(message));
            }
        },
        || drop(model),
        crate::memory::release_memory,
    );
}

/// Where a launcher opens: the named output (None: the compositor's choice), its name, its scale and
/// its logical size.
pub(super) struct OpenTarget {
    pub(super) named: Option<wl_output::WlOutput>,
    pub(super) output_name: Option<String>,
    pub(super) scale: i32,
    pub(super) output_size: (u32, u32),
}

/// What an open launcher must not share the screen with goes: a previous launcher, the notepad,
/// the capture selector, the colour picker, a popup.
pub(super) fn close_others(app: &mut App) {
    if app.launcher.is_some() {
        app.launcher_close(CloseReason::Replaced);
    }
    // Never open together with the quick notepad: it saves and goes.
    if app.notes_is_open() {
        app.notes_guarded("replaced", |app| app.notes_close(CloseReason::Replaced));
    }
    // Never open together with the capture selector or the colour picker: they cancel and go.
    app.select_close(crate::features::captures::select_app::SelectClose::Replaced);
    app.pick_close(crate::features::captures::pick_app::PickClose::Replaced);
    // One of the two at a time: an open popup (menu, calendar, tooltip) goes.
    app.popup_close(PopupClose::Launcher);
}

/// The output the launcher opens on and its sizing: the focused one found by name, else the
/// first one (the compositor's choice is usually the focused one; unknown here).
pub(super) fn open_target(app: &App) -> OpenTarget {
    let wanted = match &app.bar.compositor {
        Feed::Ready(c) => c.focused_output().map(str::to_owned),
        _ => None,
    };
    let named =
        wanted.as_deref().and_then(|n| app.outputs.outputs().find(|o| app.outputs.info(o).and_then(|i| i.name).as_deref() == Some(n)));
    let output_name = named.as_ref().and(wanted);
    // Sizing: the named output, else the first one (the compositor's
    // choice is usually the focused one; unknown here).
    let info = named.clone().or_else(|| app.outputs.outputs().next()).and_then(|o| app.outputs.info(&o));
    let scale = info.as_ref().map_or(1, |i| i.scale_factor).max(1);
    let output_size = info.as_ref().and_then(|i| i.logical_size).map_or(FALLBACK_OUTPUT_SIZE, |(w, h)| (w.max(1) as u32, h.max(1) as u32));
    OpenTarget { named, output_name, scale, output_size }
}

/// The box's layout and physical size for this output, the panel fixed once per open: the box keeps
/// this size whatever gets selected.
pub(super) fn open_geometry(
    fonts: &mut Fonts,
    model: &mut Launcher,
    cells: (u16, u16),
    advance: f32,
    row_height: u32,
    scale: i32,
) -> (BoxLayout, (u32, u32)) {
    open_panel_for_open(cells.0, cells.1, model);
    let layout = open_layout(cells.0, cells.1, model);
    view::fit(model, &layout);
    let size = layout_size(&layout, advance, row_height, scale, &box_frame(fonts, scale, model));
    (layout, size)
}

/// Resets the model's `$PATH` list for a script menu.
pub(super) fn reset_script_path(model: &mut Launcher) {
    // The single copy of the scan's $PATH lives on the model
    // (`Launcher::path_dirs`, read by both the preview and
    // `RunContext`). For the app launcher and the calculator (which
    // also sets `path_dirs`), `launcher_open_apps`
    // (host.rs) already set it, on `model`, from the one `ScanEnv` it
    // reads for the scan itself — read a second time here, it would
    // just be overwritten with the same value a few lines later. A script menu runs nothing through
    // $PATH: reset to empty, cheaply (no environment read).
    if model.is_script() {
        model.path_dirs = open_path_dirs(true, |k| std::env::var_os(k));
    }
}

/// The scrims, then the box's layer surface on the target output (None: the compositor's choice).
pub(super) fn open_box(
    app: &mut App,
    qh: &QueueHandle<App>,
    size: (u32, u32),
    named: Option<&wl_output::WlOutput>,
) -> (Vec<Scrim>, LayerSurface) {
    // Scrims created BEFORE the box (2026-10-05):
    // both now live on `scrim_layer()`, the SAME
    // layer as the box, instead of the scrims' former `Layer::Top` —
    // Hyprland draws the Top layer BENEATH a fullscreen window, so a
    // scrim there would never catch a click while the user is in a
    // fullscreen game, and "click outside" would silently stop working.
    // Within one layer, wlr-layer-shell stacks surfaces by creation
    // order: created last, the box ends up on top of its own scrims, so
    // a click actually reaches it instead of being swallowed by a scrim
    // stacked above it.
    let scrims = app.launcher_scrims(qh);
    let surface = app.compositor.create_surface(qh);
    let box_layer = app.layers.create_layer_surface(qh, surface, Layer::Overlay, Some(NAMESPACE), named);
    box_layer.set_size(size.0, size.1);
    box_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    box_layer.commit();
    (scrims, box_layer)
}

/// A built-in that spawns has its program checked while the box is still open: a missing one is
/// said in the box, which stays (None: nothing to run, the activation is over).
fn prepare_builtin(app: &mut App, a: &Activation) -> Option<Option<Vec<String>>> {
    match a {
        Activation::Tool(ToolAction::Builtin { index, choice, text }) => {
            match app.tools_prepare(*index, choice.as_deref(), text.as_deref()) {
                Ok(argv) => Some(argv),
                Err(m) => {
                    if let Some(open) = app.launcher.as_mut() {
                        open.model.show_message(m);
                    }
                    app.launcher_redraw();
                    None
                }
            }
        }
        _ => Some(None),
    }
}

/// Runs an activation: a failure shows in the box, which stays open; a success replies, closes or
/// replays the built-in's verb once the box is gone.
pub(super) fn activate(app: &mut App, a: Activation) {
    let Some(prepared) = prepare_builtin(app, &a) else { return };
    let App { launcher, exec, .. } = app;
    let Some(open) = launcher.as_mut() else { return };
    // Cloned out: `perform` needs `&mut open.model`, which the
    // single source of truth (`Launcher::path_dirs`)
    // would otherwise keep borrowed immutably for `ctx`.
    let path_dirs = open.model.path_dirs.clone();
    let ctx = RunContext {
        exec: exec.as_ref(),
        spawner: open.spawner,
        history_path: open.history_path.as_deref(),
        // The scan's $PATH: a program missing from it is reported in the box.
        path_dirs: &path_dirs,
    };
    match run::perform(&mut open.model, a, &ctx) {
        Err(m) => {
            // A launch failure shows in the box, which stays open.
            open.model.show_message(m);
            app.launcher_redraw();
        }
        Ok(Done::Reply(mut reply)) => {
            let (pending, owner, password) = (open.reply.take(), std::mem::take(&mut open.owner), open.model.password);
            match owner {
                ScriptOwner::Client => outcome::reply_to_client(pending, &mut reply, password),
                // The Shield picker: a chosen position runs `allow`, the client hears Done
                // (or why not); typed text and every other answer run nothing.
                ScriptOwner::Shield(ids) => {
                    let answer = app.shield_picked(&ids, reply);
                    if let Some(p) = pending {
                        p.reply(&answer);
                    }
                }
            }
            app.launcher_close(CloseReason::Activated);
        }
        Ok(Done::Close) => app.launcher_close(CloseReason::Activated),
        Ok(Done::Type { argv, text, record }) => outcome::type_after_close(app, (&argv, &text, &record)),
        Ok(Done::ShowFolder(items)) => outcome::show_after_close(app, items),
        // The built-in's verb is replayed once the box is gone, as the socket verb would
        // (this runs inside `launcher_guarded`: a panic there is caught like the box's).
        Ok(Done::Builtin(i)) => {
            app.launcher_close(CloseReason::Activated);
            let qh = app.qh.clone();
            app.run_builtin(&qh, i, prepared);
        }
        Ok(Done::BuiltinChoice(i, choice)) => {
            // The open's `[wallpaper]`, read at open, moved out: the box goes with the close.
            let wallpaper = std::mem::take(&mut open.model.config.wallpaper);
            app.launcher_close(CloseReason::Activated);
            app.run_builtin_choice(i, &choice, &wallpaper);
        }
    }
}
