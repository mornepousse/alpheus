//! `Bar`, the state itself: what each source last said, and `apply`, which changes it.
//!
//! `apply` is the one place a message changes the state.

use crate::state::capture_view::CaptureView;
use crate::state::custom::CustomSlot;
use crate::state::failed::Failed;
use crate::state::feed::Feed;
use crate::state::msg::Msg;
use alpheus_base::sys::clock::LocalTime;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::resources::readings::Resources;
use alpheus_sources::session::tray::tray_icon::TrayIcon;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::shield::shield_view::ShieldView;
use alpheus_vocab::timer::timer_chip::TimerChip;

#[derive(Debug, Clone)]
pub struct Bar {
    pub config: BarConfig,
    pub compositor: Feed<CompositorState>,
    pub clock: Option<LocalTime>,
    pub sound: Feed<SoundState>,
    pub network: Feed<NetState>,
    pub bluetooth: Feed<BtState>,
    pub battery: Feed<PowerState>,
    /// The power profile, for the quick panel; nothing in the bar draws it.
    pub profile: Feed<ProfileState>,
    pub resources: Resources,
    /// The failed-units counts (the system manager's and the user manager's), drawn by the `failed` module.
    pub failed: Failed,
    /// The tray's icons, in registration order; empty at start.
    pub tray: Vec<TrayIcon>,
    /// The media module's mark and title; None until a player plays or pauses, and again when none does.
    pub media: Option<MediaView>,
    /// The bell; None until the notification server says anything (no bell drawn).
    pub notifications: Option<NotifyView>,
    /// The timer's chip; None until the wiring sends one (and when `[timer] idle = "hidden"` at rest).
    pub timer: Option<TimerChip>,
    /// The active custom slots, in `bar.toml` order; empty at start (nothing drawn).
    pub custom: Vec<CustomSlot>,
    /// What the privacy indicators show, set by the daemon when its machine changes; empty without the module.
    pub privacy: CaptureView,
    /// How much of each module takes its hue: the theme's setting, written by the wiring
    /// at start and on every theme reload. `None` until then: no module takes its hue.
    pub module_colors: ModuleColors,
    /// The bar's shape: its block spacing here, its pixels in the painter. Written
    /// by the wiring like `module_colors`; `Flat` until then.
    pub style: BarStyle,
    /// Shield mode's view; None without `[shield]`. Set by `ShieldApp`, never by a message.
    pub shield: Option<ShieldView>,
    /// `dividers`: the output and first cell of the block under the pointer, kept by
    /// `bar_pointer` and read by `bar_background`; None under any other style.
    pub hover: Option<(String, u16)>,
}

/// Puts `v` in `slot`; true if it changed.
pub(super) fn set_if_changed<T: PartialEq>(slot: &mut T, v: T) -> bool {
    if *slot == v {
        false
    } else {
        *slot = v;
        true
    }
}

/// Puts `v` in `slot` (None: down); true if it changed.
fn update<T: PartialEq>(slot: &mut Feed<T>, v: Option<T>) -> bool {
    set_if_changed(
        slot,
        match v {
            Some(x) => Feed::Ready(x),
            None => Feed::Down,
        },
    )
}

/// What the bar draws of the sound: the sink's volume, or the source's state ("…", "–"); None
/// without the volume module (the OSD alone keeps pw-dump running): nothing drawn, nothing to
/// compare.
fn sound_drawing(f: &Feed<SoundState>, drawn: bool) -> Option<Feed<Option<alpheus_ipc::backends::sound::volume::Volume>>> {
    if !drawn {
        return None;
    }
    Some(match f {
        Feed::Waiting => Feed::Waiting,
        Feed::Down => Feed::Down,
        Feed::Ready(s) => Feed::Ready(s.sink),
    })
}

/// Same bar drawing from the compositor: its workspaces, focused window, keyboard layout and mode
/// (None unless the keyboard is wanted). The launcher's `toplevels` are not drawn: a background
/// title change (niri publishes every one) is stored without a redraw.
fn same_drawing(a: &Feed<CompositorState>, b: &Feed<CompositorState>) -> bool {
    match (a, b) {
        (Feed::Ready(a), Feed::Ready(b)) => {
            a.workspaces == b.workspaces && a.window == b.window && a.layout == b.layout && a.mode == b.mode
        }
        (Feed::Waiting, Feed::Waiting) | (Feed::Down, Feed::Down) => true,
        _ => false,
    }
}

impl Bar {
    /// The background `output`'s bar paints with: the bar's style and module colours, `opacity`,
    /// the grid's blocks and, under `dividers`, the block under the pointer on that output.
    /// `hover` holds a first column: if the layout moves a block before the pointer does, that
    /// column is stale until the next motion re-reads the blocks (at most one frame off).
    pub fn background<'a>(
        &self,
        output: &str,
        opacity: f32,
        grid: &'a crate::layout::grid::Grid,
    ) -> crate::paint::background::Background<'a> {
        let hovered = self.hover.as_ref().filter(|(name, _)| name == output).map(|&(_, start)| start);
        crate::paint::background::Background {
            style: self.style,
            opacity,
            module_colors: self.module_colors,
            groups: grid.groups(),
            hovered,
        }
    }

    pub fn new(config: BarConfig) -> Bar {
        Bar {
            config,
            privacy: CaptureView::default(),
            compositor: Feed::Waiting,
            clock: None,
            sound: Feed::Waiting,
            network: Feed::Waiting,
            bluetooth: Feed::Waiting,
            battery: Feed::Waiting,
            profile: Feed::Waiting,
            resources: Resources::default(),
            failed: Failed::default(),
            tray: Vec::new(),
            media: None,
            notifications: None,
            timer: None,
            custom: Vec::new(),
            module_colors: ModuleColors::None,
            style: BarStyle::Flat,
            shield: None,
            hover: None,
        }
    }

    /// Applies a message; true if the display may have changed.
    // one row per message: the ones that change nothing stay spelled out, each with its reason.
    #[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
    pub fn apply(&mut self, m: Msg) -> bool {
        match m {
            Msg::Compositor(e) => {
                let new = match e {
                    Some(s) => Feed::Ready(s),
                    None => Feed::Down,
                };
                let redraw = !same_drawing(&self.compositor, &new);
                // Always kept: an open launcher reads the toplevels from here.
                self.compositor = new;
                redraw
            }
            Msg::Clock(h) => set_if_changed(&mut self.clock, Some(h)),
            Msg::Sound(s) => {
                // The sink list is the open quick panel's (`quick_take` moved it there): never kept here.
                let s = s.map(|s| SoundState { sinks: None, ..s });
                // The bar draws the sink only: a microphone or label change is kept for the OSD
                // (which reads it from this same message, before) without a redraw.
                let drawn = self.config.modules.contains(&ModuleId::Volume);
                let before = sound_drawing(&self.sound, drawn);
                update(&mut self.sound, s);
                before != sound_drawing(&self.sound, drawn)
            }
            Msg::Network(s) => update(&mut self.network, s),
            Msg::Bluetooth(s) => update(&mut self.bluetooth, s),
            Msg::Battery(s) => update(&mut self.battery, s),
            // Kept for the quick panel (`quick/app/mod.rs` repaints it): no bar redraw.
            Msg::Profile(p) => {
                update(&mut self.profile, p);
                false
            }
            // The open quick panel's (`quick/app/mod.rs` takes it first): never kept, no bar redraw.
            Msg::Wifi { .. } | Msg::Bt { .. } | Msg::Vpn { .. } => false,
            // A count going unknown keeps the last known one: a transient outage neither
            // hides the module nor re-arms the notice.
            Msg::Units(n) => n.is_some() && set_if_changed(&mut self.failed.system, n),
            Msg::UnitsRead | Msg::Uplink(_) => false,
            Msg::UserUnits(n) => n.is_some() && set_if_changed(&mut self.failed.user, n),
            Msg::Resources(s) => self.resources.push(s),
            Msg::Tray(icons) => set_if_changed(&mut self.tray, icons),
            Msg::Media(view) => set_if_changed(&mut self.media, view),
            Msg::Notifications(view) => set_if_changed(&mut self.notifications, Some(view)),
            Msg::Timer(chip) => set_if_changed(&mut self.timer, chip),
            Msg::Custom(slots) => set_if_changed(&mut self.custom, slots),
        }
    }
}
