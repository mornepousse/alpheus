//! The bar's pure state: what the sources have said, and nothing else.
//!
//! `Msg` is everything a source can say (a compositor's workspaces, a sound reading, a D-Bus
//! domain's state, a timer's chip, the notifications' view) and `Bar::apply` is the one place a
//! message changes the state. It answers whether anything the bar draws changed, so the loop
//! repaints only then; `layout` derives each screen's grid from this state, and `segments` the
//! cells of one module. Nothing here reads a clock, a file or the system: the wiring hands in what
//! it has read.
//!
//! Never:
//! - keep what no module draws: a list the quick panel reads lives in the panel while it is open
//!   (`the_bar_never_keeps_a_sink_list`, in this file's own tests), so the bar at rest stays small;
//! - report a change that is not one: `set_if_changed` is how a message that says the same thing
//!   again costs no repaint (`set_if_changed_stores_and_reports_only_a_change`);
//! - read a source that is down as a state of its own: the module keeps its last reading and shows
//!   its icon with `–` (docs/decisions.md, "A source that is down is not a state").
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/tour.md (one message from the source to the
//! pixels), docs/features/bar.md ("How it is built").

pub mod capture_view;
pub mod modules;

use crate::state::capture_view::CaptureView;
use alpheus_base::clock::LocalTime;
use alpheus_common::theme::settings::{BarStyle, ModuleColors};
use alpheus_compositor::compositor::CompositorState;
use alpheus_config::config::{BarConfig, ModuleId};
use alpheus_sources::system::{BtState, BtView, NetState, ProfileState, Resources, Sample, SoundState, VpnState, WifiState};
use alpheus_sources::tray::TrayIcon;
use alpheus_vocab::vocab::{MediaView, NotifyView, PowerState, ShieldView, TimerChip};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Feed<T> {
    /// Nothing received yet: "…".
    Waiting,
    /// Source down: "–".
    Down,
    Ready(T),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// None: the compositor source is down.
    Compositor(Option<CompositorState>),
    Clock(LocalTime),
    /// None: that source is down ("–").
    Sound(Option<SoundState>),
    Network(Option<NetState>),
    Bluetooth(Option<BtState>),
    Battery(Option<PowerState>),
    /// power-profiles-daemon; None: the system bus is down.
    Profile(Option<ProfileState>),
    /// The quick panel's Wi-Fi, only while the panel is open: moved into it
    /// (`quick_take`), never kept by the bar. `state` None: the panel closed, or the system bus is
    /// down. `open`: the panel's open it was read for (`WifiTap::snapshot`); None, the bus down: any.
    Wifi {
        open: Option<u64>,
        state: Option<WifiState>,
    },
    /// The quick panel's Bluetooth, only while it is open: the panel's
    /// (`quick/app/mod.rs` takes it), never kept by the bar. `state` None: the panel closed, BlueZ
    /// gone or the system bus down. `open`: as `Wifi`'s (`BtTap::snapshot`).
    Bt {
        open: Option<u64>,
        state: Option<BtView>,
    },
    /// The quick panel's VPN profiles and active VPN connections, only while
    /// it is open: the panel's, never kept by the bar. `state` None: the panel closed or the system
    /// bus down. `open`: as `Wifi`'s (`VpnTap::snapshot`).
    Vpn {
        open: Option<u64>,
        state: Option<VpnState>,
    },
    /// systemd's count of failed units on the system bus; None: not read,
    /// nobody owns systemd1, its read failed, or the system bus is down.
    Units(Option<u32>),
    /// The Wi-Fi uplink, only with `[auto] shield` (`sources::dbus::uplink`): read by the automatic
    /// behaviours before the bar keeps anything, never drawn.
    Uplink(alpheus_sources::uplink::Uplink),
    /// The failed-units count was just read, whatever it said (sent outside the published state: a
    /// second read of the same count changes nothing the bar draws). No redraw: it asks the user
    /// manager's count again (the user's own link, `failed/app/mod.rs`).
    UnitsRead,
    /// The user manager's count of failed units, from the session bus (the system's is `Units`);
    /// None: not read, no user manager, or the session bus is down.
    UserUnits(Option<u32>),
    Resources(Sample),
    /// The tray's shown items, rebuilt whole by the wiring.
    Tray(Vec<TrayIcon>),
    /// What the media module shows; None: no player, or every player stopped.
    Media(Option<MediaView>),
    /// What the bell shows: the unread count, do-not-disturb, whether the
    /// name is ours. Sent by the wiring from the first word of the server on.
    Notifications(NotifyView),
    /// What the timer's chip shows; None: hidden.
    Timer(Option<TimerChip>),
}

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

/// The failed units of each manager: None when that count is unknown (a source that is down is not
/// a state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Failed {
    /// The system manager's, from the system bus.
    pub system: Option<u32>,
    /// The user manager's, from the session bus.
    pub user: Option<u32>,
}

/// The system count plus the user count, each when known; None when neither is known.
///
/// A count never known is left out of the sum, and nothing is drawn while neither has ever been
/// known. See docs/decisions.md,
/// "A source that is down is not a state".
pub fn failed_total(f: &Failed) -> Option<u32> {
    match (f.system, f.user) {
        (None, None) => None,
        // `saturating_add` stops at the largest `u32` instead of wrapping round.
        (system, user) => Some(system.unwrap_or(0).saturating_add(user.unwrap_or(0))),
    }
}

/// Puts `v` in `slot`; true if it changed.
fn set_if_changed<T: PartialEq>(slot: &mut T, v: T) -> bool {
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
fn sound_drawing(f: &Feed<SoundState>, drawn: bool) -> Option<Feed<Option<alpheus_common::backends::Volume>>> {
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
    pub fn background<'a>(&self, output: &str, opacity: f32, grid: &'a crate::layout::grid::Grid) -> crate::paint::Background<'a> {
        let hovered = self.hover.as_ref().filter(|(name, _)| name == output).map(|&(_, start)| start);
        crate::paint::Background { style: self.style, opacity, module_colors: self.module_colors, groups: grid.groups(), hovered }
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
            module_colors: ModuleColors::None,
            style: BarStyle::Flat,
            shield: None,
            hover: None,
        }
    }

    /// Applies a message; true if the display may have changed.
    // one row per message: the ones that change nothing stay spelled out, each with its reason.
    #[allow(clippy::match_same_arms)]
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
        }
    }
}

#[cfg(test)]
mod tests;
