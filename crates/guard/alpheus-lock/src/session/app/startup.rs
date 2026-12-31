//! `App::new`: binds the globals the lock needs and asks the compositor for the lock.

use super::*;

impl App {
    pub(super) fn new(
        globals: &GlobalList,
        qh: &QueueHandle<App>,
        conn: Connection,
        handle: LoopHandle<'static, App>,
        children: Children,
        painter: Painter,
        names: Names,
    ) -> Result<App, String> {
        let compositor = CompositorState::bind(globals, qh).map_err(|e| format!("wl_compositor: {e}"))?;
        let shm = Shm::bind(globals, qh).map_err(|e| format!("wl_shm: {e}"))?;
        let viewporter = globals.bind::<WpViewporter, _, _>(qh, 1..=1, ()).ok();
        let subcompositor = SubcompositorState::bind(compositor.wl_compositor().clone(), globals, qh).ok();
        let background = background_plan(viewporter.is_some(), subcompositor.is_some());
        if let Some(line) = background.notice() {
            log(line);
        }
        let lock_state = SessionLockState::new(globals, qh);
        let lock = lock_state.lock(qh).map_err(|e| format!("the compositor offers no ext-session-lock-v1: {e}"))?;
        Ok(App {
            handle,
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            compositor,
            shm,
            viewporter,
            subcompositor,
            background,
            pixel: None,
            conn,
            seats: SeatState::new(globals, qh),
            seat: None,
            keyboard: None,
            retired: Retired::default(),
            focus: None,
            mods: Mods::default(),
            caps: false,
            layouts: Vec::new(),
            layout_index: 0,
            field: Field::new(),
            decoder: Decoder::new(),
            deadline: DeadlineTimer::new(),
            _lock_state: lock_state,
            lock: Some(lock),
            locked: false,
            surfaces: Vec::new(),
            children,
            link_token: None,
            painter,
            names,
            time: String::new(),
            date: String::new(),
            minute: None,
            exit: None,
        })
    }
}
