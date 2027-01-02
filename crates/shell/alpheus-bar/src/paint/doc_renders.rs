//! The documentation's images: the sample bar under every style, on a wallpaper. It is painted
//! with the real font, and the wallpaper is fictional. `#[ignore]`d and inert unless
//! `ALPHEUS_RENDER_DIR` names the folder to write `style-<name>.png` into (`docs/images/`). Not a
//! test of the painter: the pixel tests are the others'.

use super::testing::write_png;
use super::tests::bar_shapes::fonts;
use super::*;
use crate::layout::placement::Placement;
use crate::state::{bar::Bar, msg::Msg};
use alpheus_base::sys::clock::LocalTime;
use alpheus_common::theme::presets::preset;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_compositor::state::{compositor_state::CompositorState, window::Window, workspace::Workspace};
use alpheus_config::bar::{
    bar_config::{BarConfig, DEFAULT_HEIGHT},
    module_id::ModuleId,
};
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::peripheral::Peripheral;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;

/// Logical px (a 1920 px screen at 125 %): the images are 3072 px wide at ×2, enough for the whole
/// sample bar with the clock centred.
const OUTPUT_WIDTH: u32 = 1536;
/// Logical rows of wallpaper under the tallest surface.
const WALLPAPER_BELOW: u32 = 14;
const SCALE: i32 = 2;

/// A fictional wallpaper: dusk blue, lighter to the bottom right.
fn wallpaper(x: u32, y: u32, w: u32, h: u32) -> [u8; 3] {
    let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
    let t = 0.55 * fy + 0.45 * fx;
    let lerp = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
    [lerp(30.0, 92.0), lerp(58.0, 112.0), lerp(98.0, 170.0)]
}

/// The sample bar: Page web — Mozilla Firefox, a mouse at 80 %, a headset at 72 %, one VPN, Wi-Fi,
/// volume 64 %, 92 %, 8 %, 8.0G, 67°, three notifications, Sun 15 Nov 13:17.
fn sample(style: BarStyle, module_colors: ModuleColors) -> Bar {
    let modules = vec![
        ModuleId::Launcher,
        ModuleId::Workspaces,
        ModuleId::Window,
        ModuleId::Clock,
        ModuleId::Peripherals,
        ModuleId::Bluetooth,
        ModuleId::Vpn,
        ModuleId::Resources,
        ModuleId::Network,
        ModuleId::Volume,
        ModuleId::Battery,
        ModuleId::Notifications,
        ModuleId::Quick,
        ModuleId::Power,
    ];
    let config = BarConfig { modules, ..BarConfig::default() };
    let mut bar = Bar::new(config);
    bar.style = style;
    bar.module_colors = module_colors;
    let workspace = |name: &str, focused: bool| Workspace {
        name: name.into(),
        reference: name.into(),
        output: String::new(),
        windows: 1,
        urgent: false,
        visible: focused,
        focused,
    };
    bar.apply(Msg::Compositor(Some(CompositorState {
        workspaces: vec![workspace("1", true)],
        window: Some(Window { class: "firefox".into(), title: "Page web — Mozilla Firefox".into() }),
        ..CompositorState::default()
    })));
    let mouse = Peripheral { kind: PeripheralKind::Mouse, name: "Mouse".into(), percent: Some(80), low: false };
    bar.apply(Msg::Battery(Some(PowerState {
        laptop: Some(Battery { percent: 92, charge: Charge::Discharging }),
        peripherals: vec![mouse],
        ..Default::default()
    })));
    bar.apply(Msg::Bluetooth(Some(BtState::On { devices: vec![BtDevice { name: "Headset".into(), battery: Some(72) }] })));
    bar.apply(Msg::Network(Some(NetState::Online { link: Link::Wifi, vpns: 1, reach: Reach::Full, connectivity: 0 })));
    bar.apply(Msg::Sound(Some(SoundState { sink: Some(Volume { percent: 64, muted: false }), ..SoundState::default() })));
    bar.apply(Msg::Resources(Sample { cpu: Some(8), memory: Some(80), temperature: Some(67), ..Sample::default() }));
    bar.apply(Msg::Notifications(NotifyView { unread: 3, dnd: false, serving: true }));
    bar.apply(Msg::Clock(LocalTime { year: 2026, month: 11, day: 15, weekday: 0, hour: 13, minute: 17, second: 0 }));
    bar
}

/// The bar under `style` over the wallpaper, at ×2, as RGB rows.
fn render(p: &mut Fonts, style: BarStyle, module_colors: ModuleColors) -> (u32, u32, Vec<u8>) {
    let roles = preset("catppuccin").expect("catppuccin").dark;
    let bar = sample(style, module_colors);
    let e = SCALE as u32;
    let placement = Placement::for_output(style, DEFAULT_HEIGHT, Some(OUTPUT_WIDTH));
    let (top, right, _, left) = placement.margin;
    let surface_w = OUTPUT_WIDTH - (left + right) as u32;
    let (w, h) = (surface_w * e, placement.surface_height * e);
    let grid = bar.grid("", columns(w - 2 * band_inset(style) * e, p.advance(SCALE)));
    let settings = alpheus_common::theme::settings::theme_settings::ThemeSettings::default();
    let mut px = vec![0u8; (w * h * 4) as usize];
    p.paint_bar(&grid, &roles, &bar.background("", settings.opacity, &grid), &mut px, (w, h, SCALE));
    // Over the wallpaper (the buffer is premultiplied BGRA).
    let (ow, oh) = (OUTPUT_WIDTH * e, (Placement::for_style(BarStyle::Notch, DEFAULT_HEIGHT).surface_height + WALLPAPER_BELOW) * e);
    let mut rgb = vec![0u8; (ow * oh * 3) as usize];
    for y in 0..oh {
        for x in 0..ow {
            let mut c = wallpaper(x, y, ow, oh);
            let (bx, by) = (i64::from(x) - i64::from(left) * i64::from(e), i64::from(y) - i64::from(top) * i64::from(e));
            if (0..i64::from(w)).contains(&bx) && (0..i64::from(h)).contains(&by) {
                let o = ((by as u32 * w + bx as u32) * 4) as usize;
                let (src, a) = ([px[o + 2], px[o + 1], px[o]], u32::from(px[o + 3]));
                for i in 0..3 {
                    c[i] = (u32::from(src[i]) + u32::from(c[i]) * (255 - a) / 255).min(255) as u8;
                }
            }
            let o = ((y * ow + x) * 3) as usize;
            rgb[o..o + 3].copy_from_slice(&c);
        }
    }
    (ow, oh, rgb)
}

#[test]
#[ignore = "writes docs/images/style-<name>.png when ALPHEUS_RENDER_DIR is set"]
fn render_every_style_for_the_docs() {
    let Some(dir) = std::env::var_os("ALPHEUS_RENDER_DIR") else { return };
    let dir = PathBuf::from(dir);
    let mut p = fonts();
    for style in BarStyle::ALL {
        let (w, h, rgb) = render(&mut p, style, ModuleColors::default());
        write_png(&dir.join(format!("style-{}.png", style.name())), w, h, &rgb);
    }
    // `pills` is a module colouring, not a style: floating under it.
    let (w, h, rgb) = render(&mut p, BarStyle::Floating, ModuleColors::Pills);
    write_png(&dir.join("style-pills.png"), w, h, &rgb);
}
