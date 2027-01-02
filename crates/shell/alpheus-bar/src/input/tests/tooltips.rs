use super::super::tooltips::*;
use crate::state::bar::Bar;
use crate::state::failed::Failed;
use crate::state::feed::Feed;
use crate::state::modules::row::ModuleRow as _;
use crate::state::modules::table::MODULES;
use alpheus_base::sys::clock::LocalTime;
use alpheus_compositor::state::{compositor_state::CompositorState, window::Window};
use alpheus_config::{bar::bar_config::BarConfig, bar::module_id::ModuleId, modules::resources::resource_item::ResourceItem};
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::resources::gpu_busy::GpuBusy;
use alpheus_sources::resources::net_rate::NetRate;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::notify::notify_view::NotifyView;

fn bar() -> Bar {
    Bar::new(BarConfig::default())
}

#[test]
fn the_clock_tooltip_is_the_full_date() {
    let mut b = bar();
    assert_eq!(clock(&b), None, "no time yet");
    b.clock = Some(LocalTime { year: 2026, month: 11, day: 27, weekday: 5, hour: 9, minute: 3, second: 0 });
    assert_eq!(clock(&b).as_deref(), Some("Friday 27 November 2026"));
}

#[test]
fn the_volume_tooltip_says_percent_or_muted() {
    let mut b = bar();
    let sound = |percent, muted| Feed::Ready(SoundState { sink: Some(Volume { percent, muted }), ..SoundState::default() });
    b.sound = sound(45, false);
    assert_eq!(volume(&b).as_deref(), Some("Volume 45 %"));
    b.sound = sound(45, true);
    assert_eq!(volume(&b).as_deref(), Some("Volume muted (45 %)"));
    b.sound = Feed::Down;
    assert_eq!(volume(&b).as_deref(), Some("Volume unavailable"));
    b.sound = Feed::Ready(SoundState::default());
    assert_eq!(volume(&b), None, "no output: the bar draws nothing");
}

/// With a `vpn` module listed, the VPN count is its tooltip's, not the network's.
#[test]
fn the_vpn_count_is_said_by_the_module_that_draws_it() {
    let mut b = bar();
    b.network = Feed::Ready(NetState::Online { link: Link::Ethernet, vpns: 2, reach: Reach::Full, connectivity: 0 });
    assert_eq!((network(&b).as_deref(), vpn(&b).as_deref()), (Some("Ethernet"), Some("2 VPNs")));
    b.network = Feed::Ready(NetState::Online { link: Link::Ethernet, vpns: 0, reach: Reach::Full, connectivity: 0 });
    assert_eq!(vpn(&b), None, "no VPN: the bar draws nothing");
}

/// What the bar asks: the `vpn` row of the module table, not a neighbour's text.
#[test]
fn the_vpn_row_says_the_count() {
    let mut b = bar();
    b.network = Feed::Ready(NetState::Online { link: Link::Ethernet, vpns: 2, reach: Reach::Full, connectivity: 0 });
    assert_eq!(ModuleId::Vpn.spec().tooltip.and_then(|f| f(&b)).as_deref(), Some("2 VPNs"));
}

#[test]
fn the_network_tooltip_says_link_vpns_and_limits() {
    let mut b = bar();
    b.config.modules.retain(|m| *m != ModuleId::Vpn);
    let online = |link, vpns, limited| {
        let (reach, connectivity) = if limited { (Reach::Limited, 3) } else { (Reach::Full, 0) };
        Feed::Ready(NetState::Online { link, vpns, reach, connectivity })
    };
    b.network = online(Link::Wifi, 0, false);
    assert_eq!(network(&b).as_deref(), Some("Wi-Fi"));
    b.network = online(Link::Ethernet, 2, false);
    assert_eq!(network(&b).as_deref(), Some("Ethernet · 2 VPNs"));
    b.network = online(Link::Wifi, 1, false);
    assert_eq!(network(&b).as_deref(), Some("Wi-Fi · 1 VPN"));
    b.network = online(Link::Wifi, 0, true);
    assert_eq!(network(&b).as_deref(), Some("Wi-Fi · limited connectivity"));
    b.network = Feed::Ready(NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Portal { uri: None }, connectivity: 2 });
    assert_eq!(network(&b).as_deref(), Some("Wi-Fi · login needed"));
    b.network = online(Link::Vpn, 0, false);
    assert_eq!(network(&b).as_deref(), Some("VPN"));
    b.network = Feed::Ready(NetState::Offline);
    assert_eq!(network(&b).as_deref(), Some("Offline"));
    b.network = Feed::Down;
    assert_eq!(network(&b).as_deref(), Some("Network unavailable"));
    b.network = Feed::Ready(NetState::Absent);
    assert_eq!(network(&b), None, "no NetworkManager: the bar draws nothing");
}

#[test]
fn the_bluetooth_tooltip_shows_the_drawn_device_whole() {
    let mut b = bar();
    let long = "Studio Headphones Pro Max Edition";
    b.bluetooth = Feed::Ready(BtState::On {
        devices: vec![
            BtDevice { name: long.into(), battery: Some(80) },
            BtDevice { name: "Second".into(), battery: None },
            BtDevice { name: "Third".into(), battery: None },
        ],
    });
    assert_eq!(bluetooth(&b).as_deref(), Some("Studio Headphones Pro Max Edition · 80 % · 2 more"), "whole, though the bar cuts it");
    b.bluetooth = Feed::Ready(BtState::On { devices: vec![BtDevice { name: long.into(), battery: None }] });
    assert_eq!(bluetooth(&b).as_deref(), Some(long));
    b.bluetooth = Feed::Ready(BtState::On { devices: vec![] });
    assert_eq!(bluetooth(&b).as_deref(), Some("Bluetooth on, nothing connected"));
    b.bluetooth = Feed::Ready(BtState::On { devices: vec![BtDevice { name: "\u{200b}".into(), battery: None }] });
    assert_eq!(bluetooth(&b).as_deref(), Some("Bluetooth connected"), "a name the bar draws as nothing");
    b.bluetooth = Feed::Ready(BtState::Off);
    assert_eq!(bluetooth(&b), None);
    b.bluetooth = Feed::Down;
    assert_eq!(bluetooth(&b).as_deref(), Some("Bluetooth unavailable"));
}

#[test]
fn the_resources_tooltip_follows_show() {
    let mut b = bar();
    assert_eq!(resources(&b), None, "no reading yet");
    b.resources.push(Sample {
        cpu: Some(12),
        memory: Some(61),
        temperature: Some(60),
        net: Some(NetRate { down: 2048, up: 0 }),
        disks: [Some(42), Some(70), None, None],
        gpu: Some(55),
        gpu_busy: Some(GpuBusy { percent: 40, idle_based: false }),
        vram: Some(30),
        memory_total: Some(156),
    });
    b.config.resources.show = vec![ResourceItem::Cpu, ResourceItem::Memory, ResourceItem::Temperature];
    assert_eq!(resources(&b).as_deref(), Some("CPU 12 % · Memory 6.1 GiB · Temperature 60 °C"));
    b.config.resources.show = vec![ResourceItem::Gpu, ResourceItem::Disk, ResourceItem::Net];
    assert_eq!(
        resources(&b).as_deref(),
        Some("GPU 40 %, 55 °C · Disk 70 % · Download 2.0K/s, upload 0B/s"),
        "in the order of show; the fullest disk and the GPU usage, as the bar draws them"
    );
    b.resources.push(Sample { gpu: Some(55), ..Sample::default() });
    b.config.resources.show = vec![ResourceItem::Gpu, ResourceItem::Disk];
    assert_eq!(resources(&b).as_deref(), Some("GPU 55 °C"), "no usage: the degrees alone, no disk figure");
    b.resources.push(Sample::default());
    b.config.resources.show = vec![ResourceItem::Cpu, ResourceItem::Memory];
    assert_eq!(resources(&b).as_deref(), Some("CPU …"), "the CPU before its first figure, as the bar draws it");
    b.config.resources.show = vec![ResourceItem::Memory];
    assert_eq!(resources(&b), None, "no figure, nothing said");
}

#[test]
fn the_window_tooltip_is_the_title_never_the_class() {
    let mut b = bar();
    let title = "A very long page title that the bar cuts — Browser";
    b.compositor = Feed::Ready(CompositorState {
        window: Some(Window { class: "secret-app-id".into(), title: title.into() }),
        ..CompositorState::default()
    });
    let text = window(&b).expect("a tooltip");
    assert_eq!(text, title);
    assert!(!text.contains("secret"), "{text}");
    b.compositor =
        Feed::Ready(CompositorState { window: Some(Window { class: "x".into(), title: String::new() }), ..CompositorState::default() });
    assert_eq!(window(&b), None, "no title, nothing said");
    b.compositor = Feed::Ready(CompositorState::default());
    assert_eq!(window(&b), None, "no focused window");
    b.compositor = Feed::Down;
    assert_eq!(window(&b).as_deref(), Some("Window unavailable"));
}

#[test]
fn the_failed_tooltip_counts_never_names() {
    let mut b = bar();
    assert_eq!(failed(&b), None, "neither count known");
    b.failed = Failed { system: Some(1), user: Some(1) };
    assert_eq!(failed(&b).as_deref(), Some("2 failed units (system 1, user 1)"));
    b.failed = Failed { system: Some(1), user: Some(0) };
    assert_eq!(failed(&b).as_deref(), Some("1 failed unit (system 1)"));
    b.failed = Failed { system: None, user: Some(3) };
    assert_eq!(failed(&b).as_deref(), Some("3 failed units (user 3)"));
    b.failed = Failed { system: Some(0), user: Some(0) };
    assert_eq!(failed(&b), None, "none failed: the bar draws nothing");
}

#[test]
fn the_bell_tooltip_counts_and_dnd() {
    let mut b = bar();
    assert_eq!(notifications(&b), None);
    b.notifications = Some(NotifyView { unread: 3, dnd: true, serving: true });
    assert_eq!(notifications(&b).as_deref(), Some("3 unread · do not disturb"));
    b.notifications = Some(NotifyView { unread: 1, dnd: false, serving: true });
    assert_eq!(notifications(&b).as_deref(), Some("1 unread"));
    b.notifications = Some(NotifyView { unread: 0, dnd: false, serving: true });
    assert_eq!(notifications(&b).as_deref(), Some("Nothing unread"));
    b.notifications = Some(NotifyView { unread: 120, dnd: false, serving: true });
    assert_eq!(notifications(&b).as_deref(), Some("120 unread"));
    b.notifications = Some(NotifyView { unread: 0, dnd: false, serving: false });
    assert_eq!(notifications(&b).as_deref(), Some("Another notification server is running"));
}

#[test]
fn waiting_feeds_have_no_tooltip() {
    let b = bar();
    for (name, f) in [
        ("clock", clock as fn(&Bar) -> Option<String>),
        ("battery", crate::layout::battery::tooltip),
        ("volume", volume),
        ("network", network),
        ("bluetooth", bluetooth),
        ("resources", resources),
        ("window", window),
        ("failed", failed),
        ("notifications", notifications),
        ("media", media),
        ("privacy", privacy),
        ("shield", shield),
        ("timer", timer),
    ] {
        assert_eq!(f(&b), None, "{name} before its first reading");
    }
}

#[test]
fn sixteen_modules_have_a_tooltip() {
    let with: Vec<ModuleId> = MODULES.iter().filter(|s| s.tooltip.is_some()).map(|s| s.id).collect();
    assert_eq!(
        with,
        [
            ModuleId::Launcher,
            ModuleId::Window,
            ModuleId::Media,
            ModuleId::Privacy,
            ModuleId::Shield,
            ModuleId::Failed,
            ModuleId::Volume,
            ModuleId::Network,
            ModuleId::Vpn,
            ModuleId::Bluetooth,
            ModuleId::Battery,
            ModuleId::Peripherals,
            ModuleId::Resources,
            ModuleId::Notifications,
            ModuleId::Timer,
            ModuleId::Clock,
        ]
    );
    // Each row points at its own module's text, not a neighbour's.
    let mut b = bar();
    b.sound = Feed::Down;
    assert_eq!(ModuleId::Volume.spec().tooltip.and_then(|f| f(&b)).as_deref(), Some("Volume unavailable"));
    b.network = Feed::Down;
    assert_eq!(ModuleId::Network.spec().tooltip.and_then(|f| f(&b)).as_deref(), Some("Network unavailable"));
}

fn ready_volume(b: &mut Bar, percent: u8) {
    b.sound = Feed::Ready(SoundState { sink: Some(Volume { percent, muted: false }), ..SoundState::default() });
}

#[test]
fn the_volume_tooltip_names_its_clicks() {
    let mut b = bar();
    ready_volume(&mut b, 40);
    assert_eq!(module(&b, ModuleId::Volume).as_deref(), Some("Volume 40 % · right: Sound tab · middle: mute · wheel: volume"));
}

#[test]
fn a_binding_changes_the_legend() {
    use alpheus_config::commands::{binding::Binding, button_bindings::ButtonBindings, verb::Verb};
    let mut b = bar();
    ready_volume(&mut b, 40);
    let buttons = ButtonBindings {
        middle: Some(Binding::Verb(Verb::None)),
        right: Some(Binding::Command(alpheus_common::exec::argv::Argv::fixed(&["foo"]))),
        wheel_up: Some(Binding::Verb(Verb::Launcher)),
        ..ButtonBindings::default()
    };
    b.config.bindings.insert(ModuleId::Volume, buttons);
    assert_eq!(
        module(&b, ModuleId::Volume).as_deref(),
        Some("Volume 40 % · right: your command · wheel up: launcher · wheel down: volume down")
    );
}

#[test]
fn no_base_text_no_tooltip() {
    let b = bar();
    assert_eq!(module(&b, ModuleId::Volume), None, "a feed still waiting shows no clicks alone");
}

#[test]
fn the_launcher_button_names_its_right_click() {
    assert_eq!(module(&bar(), ModuleId::Launcher).as_deref(), Some("Launcher · right: Tools menu"));
}

#[test]
fn the_legend_follows_the_dispatch() {
    use crate::input::actions;
    use crate::input::button::Button;
    use crate::layout::target::Target;
    let b = bar();
    for spec in MODULES.iter().filter(|s| s.tooltip.is_some()) {
        let m = spec.id;
        let t = Target::Module(m);
        let legend = clicks(&b, m).unwrap_or_default();
        let acts = |button| {
            actions::action(&b, "DP-1", &t, button).is_some()
                || actions::direct::toggles_dnd(&t, button)
                || actions::direct::opens_tools(&t, button)
                || actions::direct::timer_middle(&t, button)
                || actions::direct::media_control(&t, button).is_some()
        };
        for (button, word) in [(Button::Right, "right:"), (Button::Middle, "middle:"), (Button::WheelUp, "wheel")] {
            assert_eq!(legend.contains(word), acts(button), "{m:?} {word} in {legend:?}");
        }
    }
}

#[test]
fn media_privacy_shield_and_the_timer_say_what_they_are_and_their_clicks() {
    use alpheus_vocab::media::media_view::MediaView;
    use alpheus_vocab::shield::shield_view::ShieldView;
    use alpheus_vocab::timer::{chip_look::ChipLook, timer_chip::TimerChip};
    let mut b = bar();
    assert_eq!(module(&b, ModuleId::Media), None, "nothing plays: no module, no tooltip");
    b.media = Some(MediaView { playing: true, title: "A Track".into() });
    assert_eq!(module(&b, ModuleId::Media).as_deref(), Some("Playing · middle: play/pause · wheel: track"));
    b.media = Some(MediaView { playing: false, title: "A Track".into() });
    assert_eq!(module(&b, ModuleId::Media).as_deref(), Some("Paused · middle: play/pause · wheel: track"));

    assert_eq!(module(&b, ModuleId::Privacy), None, "nothing captured: no tooltip");

    assert_eq!(module(&b, ModuleId::Shield), None, "Shield off: no glyph, no tooltip");
    b.shield = Some(ShieldView { state: Some(true), switching: false, failed_until: None, can_list: false, can_allow: false });
    assert_eq!(module(&b, ModuleId::Shield).as_deref(), Some("Shield mode on · right: Network tab"));

    b.timer = Some(TimerChip { glyph: '󰔛', text: None, look: ChipLook::Idle });
    assert_eq!(module(&b, ModuleId::Timer).as_deref(), Some("Focus timer · middle: pause"));
    // The tooltip is taken once and never refreshed: a time in it would freeze beside the chip
    // that counts, so it says the state only.
    for (look, word) in
        [(ChipLook::Running, "running"), (ChipLook::Paused, "paused"), (ChipLook::Done, "done"), (ChipLook::Warn, "power off soon")]
    {
        b.timer = Some(TimerChip { glyph: '󰔛', text: Some("24:13".into()), look });
        assert_eq!(module(&b, ModuleId::Timer), Some(format!("Focus timer {word} · middle: pause")), "{look:?}");
    }
}

#[test]
fn a_capture_reads_in_progress_and_names_no_app() {
    let mut b = bar();
    let screen = alpheus_vocab::privacy::indicator::Indicator { names: Vec::new(), unnamed: true };
    b.privacy =
        crate::state::capture_view::CaptureView::new(alpheus_vocab::privacy::capture::Capture { screen, ..Default::default() }, false);
    let text = module(&b, ModuleId::Privacy).expect("a capture shows");
    assert!(text.starts_with("Capture in progress"), "{text}");
    assert!(text.ends_with("middle: mute microphone"), "{text}");
}
