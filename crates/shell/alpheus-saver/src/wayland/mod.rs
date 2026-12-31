//! Wayland event loop, layer surfaces and animation tick for `alpheus-saver`.

mod handlers;
mod outputs;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use alpheus_common::local_time::clock::LocalTime;
use alpheus_common::process::shutdown;
use smithay_client_toolkit::compositor::CompositorState;
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, channel};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_pointer, wl_seat};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::registry::RegistryState;
use smithay_client_toolkit::seat::SeatState;
use smithay_client_toolkit::shell::wlr_layer::LayerShell;
use smithay_client_toolkit::shm::Shm;

use crate::banner::Banner;
use crate::cli::{MAX_PIXEL_SIZE, MIN_PIXEL_SIZE, Options};
use crate::dismiss::{Command, Dismiss};
use crate::log::write as log;
use crate::render::palette::Palette;
use crate::scenes::{SceneKind, runtime_seed};
use outputs::OutputSurface;

pub const EXIT_OK: i32 = 0;
pub const EXIT_ERROR: i32 = 1;

/// How long the `--preview` hint banner stays visible after opening or switching scenes.
const BANNER_DURATION: Duration = Duration::from_millis(2800);

pub(crate) struct App {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layers: LayerShell,
    shm: Shm,
    seats: SeatState,
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    retired_keyboards: Vec<wl_keyboard::WlKeyboard>,
    surfaces: Vec<OutputSurface>,
    palette: Palette,
    banner: Banner,
    scene_kind: SceneKind,
    pixel_size: u32,
    clock: bool,
    preview: bool,
    cycle_every: Option<Duration>,
    last_cycle: Instant,
    banner_until: Option<Instant>,
    base_seed: u64,
    dismiss: Dismiss,
    last_tick: Instant,
    exit: Option<i32>,
}

impl App {
    fn apply_command(&mut self, cmd: Command, now: Instant) {
        match cmd {
            Command::None => {}
            Command::Exit => self.exit = Some(EXIT_OK),
            Command::NextScene => {
                self.scene_kind = self.scene_kind.next();
                self.last_cycle = now;
                self.rebuild_scenes();
                self.banner_until = Some(now + BANNER_DURATION);
                self.redraw_all(now);
            }
            Command::PrevScene => {
                self.scene_kind = self.scene_kind.prev();
                self.last_cycle = now;
                self.rebuild_scenes();
                self.banner_until = Some(now + BANNER_DURATION);
                self.redraw_all(now);
            }
            Command::ToggleClock => {
                self.clock = !self.clock;
                self.banner_until = Some(now + BANNER_DURATION);
                self.redraw_all(now);
            }
            Command::PixelUp => {
                if self.pixel_size < MAX_PIXEL_SIZE {
                    self.pixel_size += 1;
                    self.rescale_all();
                    self.banner_until = Some(now + BANNER_DURATION);
                    self.redraw_all(now);
                }
            }
            Command::PixelDown => {
                if self.pixel_size > MIN_PIXEL_SIZE {
                    self.pixel_size -= 1;
                    self.rescale_all();
                    self.banner_until = Some(now + BANNER_DURATION);
                    self.redraw_all(now);
                }
            }
        }
    }

    fn rebuild_scenes(&mut self) {
        for (idx, s) in self.surfaces.iter_mut().enumerate() {
            let seed = self.base_seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            s.switch_scene(self.scene_kind, seed, &self.banner);
        }
    }

    fn rescale_all(&mut self) {
        for (idx, s) in self.surfaces.iter_mut().enumerate() {
            let seed = self.base_seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            s.update_canvas_size(self.pixel_size, self.scene_kind, seed, &self.banner);
        }
    }

    fn step_and_draw(&mut self, now: Instant) {
        if let Some(period) = self.cycle_every
            && now.saturating_duration_since(self.last_cycle) >= period
        {
            self.scene_kind = self.scene_kind.next();
            self.last_cycle = now;
            self.rebuild_scenes();
            if self.preview {
                self.banner_until = Some(now + BANNER_DURATION);
            }
        }
        let dt_ms = now.saturating_duration_since(self.last_tick).as_millis().min(200) as u32;
        self.last_tick = now;
        for s in &mut self.surfaces {
            s.step(dt_ms);
        }
        self.redraw_all(now);
    }

    fn redraw_all(&mut self, now: Instant) {
        let clock_time = self.clock.then(|| LocalTime::now().0);
        let show_banner = self.preview && self.banner_until.is_some_and(|until| now < until);
        for s in &mut self.surfaces {
            s.paint(&self.shm, &self.palette, self.pixel_size, clock_time, show_banner, self.scene_kind);
        }
    }

    fn release_keyboard(&mut self) {
        if let Some(k) = self.keyboard.take() {
            if k.version() >= 3 {
                k.release();
            }
            self.retired_keyboards.push(k);
        }
    }

    fn release_pointer(&mut self) {
        if let Some(p) = self.pointer.take()
            && p.version() >= 3
        {
            p.release();
        }
    }
}

/// Runs the Wayland screensaver until dismissed or signalled; returns the exit code.
pub fn run(opts: Options, palette: Palette, banner: Banner) -> i32 {
    let signals = if let Ok(s) = shutdown::block_signals() {
        Some(s)
    } else {
        log("signals could not be blocked");
        None
    };

    let Ok(conn) = Connection::connect_to_env() else {
        log("wayland connection failed");
        return EXIT_ERROR;
    };
    let Ok((globals, event_queue)) = registry_queue_init::<App>(&conn) else {
        log("wayland registry init failed");
        return EXIT_ERROR;
    };
    let qh: QueueHandle<App> = event_queue.handle();

    let Ok(compositor) = CompositorState::bind(&globals, &qh) else {
        log("wl_compositor unavailable");
        return EXIT_ERROR;
    };
    let Ok(layers) = LayerShell::bind(&globals, &qh) else {
        log("wlr-layer-shell unavailable");
        return EXIT_ERROR;
    };
    let Ok(shm) = Shm::bind(&globals, &qh) else {
        log("wl_shm unavailable");
        return EXIT_ERROR;
    };

    let Ok(mut event_loop): Result<EventLoop<'static, App>, _> = EventLoop::try_new() else {
        log("event loop creation failed");
        return EXIT_ERROR;
    };
    let handle = event_loop.handle();
    if WaylandSource::new(conn.clone(), event_queue).insert(handle.clone()).is_err() {
        log("wayland source registration failed");
        return EXIT_ERROR;
    }

    // Signal watcher thread: wakes the loop cleanly on SIGTERM / SIGINT / SIGHUP. The signals are
    // blocked before it exists, so it alone takes them, in `sigwait` (`process::shutdown`); it never
    // runs otherwise and lives only while the saver does. The daemon's guard thread works the same
    // way: calloop's own signal source would need a feature and signalfd for one wait.
    let stop_flag = Arc::new(AtomicBool::new(false));
    if let Some(sigset) = signals {
        let (tx, rx) = channel::channel::<()>();
        let stop_clone = Arc::clone(&stop_flag);
        let _ = handle.insert_source(rx, |_, (), app: &mut App| {
            app.exit = Some(EXIT_OK);
        });
        let _ = std::thread::Builder::new().name("signal".into()).spawn(move || {
            let _ = shutdown::wait_signal(&sigset);
            stop_clone.store(true, Ordering::SeqCst);
            let _ = tx.send(());
        });
    }

    // Periodic animation tick at `opts.fps`.
    let frame_period = Duration::from_millis(u64::from((1000 / opts.fps.max(1)).max(1)));
    if handle
        .insert_source(Timer::from_duration(frame_period), move |_, (), app: &mut App| {
            app.step_and_draw(Instant::now());
            TimeoutAction::ToDuration(frame_period)
        })
        .is_err()
    {
        log("frame timer registration failed");
        return EXIT_ERROR;
    }

    let now = Instant::now();
    let base_seed = runtime_seed();
    let scene_kind = opts.scene.unwrap_or_else(|| SceneKind::pick(base_seed));
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        layers,
        shm,
        seats: SeatState::new(&globals, &qh),
        seat: None,
        keyboard: None,
        pointer: None,
        retired_keyboards: Vec::new(),
        surfaces: Vec::new(),
        palette,
        banner,
        scene_kind,
        pixel_size: opts.pixel_size,
        clock: opts.clock,
        preview: opts.preview,
        cycle_every: opts.cycle_secs.map(|s| Duration::from_secs(u64::from(s))),
        last_cycle: now,
        banner_until: opts.preview.then_some(now + BANNER_DURATION),
        base_seed,
        dismiss: Dismiss::new(now, opts.preview),
        last_tick: now,
        exit: None,
    };

    // Cover every output already advertised by the registry.
    let initial_outputs: Vec<_> = app.outputs.outputs().collect();
    for output in initial_outputs {
        app.cover_output(&qh, output);
    }

    while app.exit.is_none() && !stop_flag.load(Ordering::SeqCst) {
        if let Err(e) = event_loop.dispatch(None, &mut app) {
            if is_end_of_session(&e) {
                log("session ended");
                app.exit = Some(EXIT_OK);
            } else {
                log("event loop dispatch failed");
                app.exit = Some(EXIT_ERROR);
            }
            break;
        }
        // Drop any released keyboards safely outside `dispatch`.
        app.retired_keyboards.clear();
    }

    app.surfaces.clear();
    app.release_keyboard();
    app.release_pointer();
    app.retired_keyboards.clear();
    let _ = conn.flush();
    app.exit.unwrap_or(EXIT_OK)
}

fn is_end_of_session(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(e);
    while let Some(err) = current {
        if let Some(io) = err.downcast_ref::<std::io::Error>()
            && matches!(io.kind(), std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset)
        {
            return true;
        }
        current = err.source();
    }
    false
}
