//! Building `App`: the globals bound in their order, then the object itself.

use crate::features::clipboard::app as clip;
use alpheus_bar::input::wheel::Wheel;
use alpheus_bar::state::bar::Bar;
use alpheus_common::exec::executor::Executor;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_paint::fonts::Fonts;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::seat::SeatState;
use smithay_client_toolkit::shell::wlr_layer::LayerShell;
use smithay_client_toolkit::shell::xdg::XdgShell;
use smithay_client_toolkit::shm::{Shm, slot::SlotPool};
use smithay_client_toolkit::{
    compositor::CompositorState, data_device_manager::DataDeviceManagerState, output::OutputState, registry::RegistryState,
};
use std::sync::Arc;

use crate::wayland::app::App;
use crate::wayland::app::globals::{bind_core, exclusive_during_grab};
use crate::wayland::input::hover_app;
use alpheus_base::log::write as log;

/// The globals the bar needs and the ones that are optional, and the feature objects that follow
/// the configuration, bound together before the `App` literal (the order of the binds is the order
/// they have always had: the core first).
struct Bindings {
    compositor: CompositorState,
    layers: LayerShell,
    shm: Shm,
    pool: SlotPool,
    viewporter: Option<WpViewporter>,
    screencopy: Option<crate::features::captures::screencopy::manager::Screencopy>,
    displays: Option<crate::features::displays::app::OutputsApp>,
    clipboard: Option<clip::ClipboardApp>,
    timer: crate::features::timer::app::TimerApp,
    failed_notice: Option<crate::features::failed::Notice>,
    hooks: Option<crate::features::hooks::app::HooksApp>,
    shield: Option<crate::features::shield::app::ShieldApp>,
    xdg: Option<XdgShell>,
}

impl Bindings {
    fn bind(globals: &GlobalList, qh: &QueueHandle<App>, bar: &Bar) -> Result<Bindings, String> {
        let (compositor, layers, shm, pool) = bind_core(globals, qh)?;
        // Optional: without it, the launcher has no click-outside scrim (logged at open).
        let viewporter = globals.bind::<WpViewporter, _, _>(qh, 1..=1, ()).ok();
        // Bound only as a global: nothing is allocated until a capture is asked for.
        let screencopy = crate::features::captures::screencopy::manager::Screencopy::bind(globals, qh);
        // Only with the module: otherwise the global is not bound at all.
        let displays = bar
            .config
            .modules
            .contains(&ModuleId::Displays)
            .then(|| crate::features::displays::app::OutputsApp::bind(globals, qh, &bar.config.displays))
            .flatten();
        let clipboard = bar.config.clipboard.enabled.then(|| clip::ClipboardApp::bind(globals, qh)).flatten();
        let timer = crate::features::timer::app::TimerApp::new(&bar.config);
        let failed_notice = alpheus_notify::failed::notice_wanted(&bar.config).then(crate::features::failed::Notice::default);
        let hooks = crate::features::hooks::app::HooksApp::new(&bar.config.hooks);
        let shield = crate::features::shield::app::ShieldApp::new(&bar.config.shield);
        // Optional: without it, no popup (menus, tooltips, calendar); the bar is unaffected.
        let xdg = XdgShell::bind(globals, qh)
            .map_err(|e| log(&format!("popups unavailable: {word}", word = alpheus_base::log::error_word(&e))))
            .ok();
        Ok(Bindings {
            compositor,
            layers,
            shm,
            pool,
            viewporter,
            screencopy,
            displays,
            clipboard,
            timer,
            failed_notice,
            hooks,
            shield,
            xdg,
        })
    }
}

impl App {
    #[expect(
        clippy::default_trait_access,
        reason = "the select, pick and menu surfaces lie inside their features: their types' paths are deep paths"
    )]
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<Self>,
        bar: Bar,
        theme_settings: ThemeSettings,
        roles: Roles,
        fonts: Fonts,
        exec: Arc<dyn Executor>,
    ) -> Result<App, String> {
        let o = Bindings::bind(globals, qh, &bar)?;
        Ok(App {
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            seats: SeatState::new(globals, qh),
            shm: o.shm,
            compositor: o.compositor,
            layers: o.layers,
            pool: o.pool,
            surfaces: Vec::new(),
            bar_hidden: false,
            pointer: None,
            wheel: Wheel::default(),
            battery: crate::features::battery::BatteryApp::new(&bar.config),
            auto: crate::features::auto::AutoApp::bound(&bar.config, globals, qh),
            settings: crate::features::settings::SettingsApp::default(),
            portal: crate::features::portal::PortalApp::new(&bar.config),
            config_errors: crate::features::config_errors::ConfigErrorsApp::default(),
            privacy: crate::features::privacy::PrivacyApp::new().ignoring(bar.config.privacy.ignore.clone()),
            bar,
            theme: crate::appearance::portal::ThemeState::new(theme_settings),
            roles,
            fonts,
            exec,
            stop: false,
            dirty: false,
            awaiting_configure: Vec::new(),
            pending_restore: Vec::new(),
            seat: None,
            data_devices: DataDeviceManagerState::bind(globals, qh).ok(),
            viewporter: o.viewporter,
            screencopy: o.screencopy,
            displays: o.displays,
            clipboard: o.clipboard,
            loop_handle: None,
            qh: qh.clone(),
            tray: crate::features::tray::TrayApp::new(),
            bus: crate::startup::bus::BusApp::new(),
            dnd: crate::features::dnd::DndApp::new(),
            hwheel: Wheel::default(),
            last_press: None,
            launcher: None,
            launcher_generation: 0,
            notes: crate::features::notes::NotesApp::new(),
            select: Default::default(),
            pick: Default::default(),
            capture: crate::features::captures::app::CaptureApp::new(),
            wallpaper: crate::features::wallpaper::app::Wallpaper::default(),
            center: crate::features::center::Center::new(),
            mail: None,
            popup: crate::shell::popup::popups::Popups::new(o.xdg, exclusive_during_grab(globals)),
            hover: hover_app::HoverApp::new(),
            media: crate::features::media::MediaApp::new(),
            bubbles: crate::features::notify::bubbles_surface::BubbleSurface::new(),
            failed_notice: o.failed_notice,
            hooks: o.hooks,
            shield: o.shield,
            osd: crate::features::osd::OsdApp::new(),
            custom: crate::features::custom::CustomApp::new(),
            quick: crate::features::quick::app::QuickApp::new(),
            units_tap: None,
            power: crate::features::power::PowerApp::new(),
            calendar: crate::features::calendar::CalendarApp::default(),
            resources: crate::features::resources::ResourcesApp::default(),
            tools: crate::features::tools::ToolsApp::new(),
            processes: crate::features::processes::ProcessesApp::new(),
            timer: o.timer,
            camera: crate::features::privacy::camera_app::Camera::new(),
            menu: Default::default(),
            windows_dirty: false,
            scan_started: None,
            opaque_scratch: Vec::new(),
        })
    }
}
