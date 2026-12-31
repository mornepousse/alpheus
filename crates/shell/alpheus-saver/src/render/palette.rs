//! Theme-derived colour palette for pixel-art scenes.
//!
//! Every colour comes from alpheus's 16 roles and 7 hues (`Roles`), pre-packed as native-endian
//! `[B, G, R, 0xFF]` words for `wl_shm::Format::Argb8888` so the hot animation loop does no
//! channel conversion or floating-point math.

use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;

/// Packs an opaque `Rgb` into the native-endian `u32` matching `wl_shm::Format::Argb8888` (`[b, g, r, 0xff]`).
#[inline]
pub const fn pack(Rgb(r, g, b): Rgb) -> u32 {
    u32::from_ne_bytes([b, g, r, 0xff])
}

/// Unpacks a native-endian BGRA word back to `Rgb`.
#[inline]
pub const fn unpack(word: u32) -> Rgb {
    let [b, g, r, _] = word.to_ne_bytes();
    Rgb(r, g, b)
}

/// Linearly blends two packed BGRA words (`a` at `pct`% over `b`).
#[inline]
pub const fn mix_packed(a: u32, b: u32, pct: u16) -> u32 {
    pack(mix(unpack(a), unpack(b), pct))
}

const fn mix_ch(x: u8, y: u8, p: u32, q: u32) -> u8 {
    ((x as u32 * p + y as u32 * q + 50) / 100) as u8
}

/// Linear channel blend: `a` at `pct`% over `b` (`pct` in `0..=100`).
pub const fn mix(a: Rgb, b: Rgb, pct: u16) -> Rgb {
    let p = if pct > 100 { 100 } else { pct } as u32;
    let q = 100 - p;
    Rgb(mix_ch(a.0, b.0, p, q), mix_ch(a.1, b.1, p, q), mix_ch(a.2, b.2, p, q))
}

/// Perceived luminance (0..=255), integer approximation.
const fn luma(Rgb(r, g, b): Rgb) -> u16 {
    ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as u16
}

/// Precomputed pixel-art palette built once from the active alpheus theme.
#[derive(Debug, Clone)]
pub struct Palette {
    pub bg_deep: u32,
    pub bg: u32,
    pub mid: u32,
    pub near: u32,
    pub raised: u32,
    pub fg: u32,
    pub fg_dim: u32,
    pub accent: u32,
    pub accent2: u32,
    pub red: u32,
    pub orange: u32,
    pub yellow: u32,
    pub green: u32,
    pub cyan: u32,
    pub blue: u32,
    pub purple: u32,
    /// 16-step fire gradient (`bg → red → orange → yellow → fg`).
    pub fire: [u32; 16],
    /// 16-step ocean depth gradient (`bg_deep → bg → tinted blue/cyan → cyan → accent`).
    pub water: [u32; 16],
    /// 8-step cellular automaton cooling trail (`bg → mid → purple → accent2 → accent → fg`).
    pub life: [u32; 8],
    /// 8-step night-sky gradient (`bg_deep → bg → blue-tinted mid`).
    pub sky: [u32; 8],
}

impl Palette {
    /// Builds a full scene palette from alpheus's resolved theme roles.
    pub fn from_roles(r: &Roles) -> Self {
        let dark = luma(r.bar_bg) < 128;
        let deep_target = if dark { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) };
        let bg_deep_rgb = mix(deep_target, r.bar_bg, 28);
        let h = &r.hues;

        let fire_stops = [r.bar_bg, mix(h.red, r.bar_bg, 55), h.red, h.orange, h.yellow, r.fg];
        let mut fire = [0u32; 16];
        fill_ramp(&mut fire, &fire_stops);

        let water_deep = mix(h.blue, bg_deep_rgb, 14);
        let water_mid = mix(h.cyan, r.bar_bg, 20);
        let water_stops = [bg_deep_rgb, water_deep, water_mid, mix(h.cyan, r.pill_bg, 38), h.cyan, r.accent];
        let mut water = [0u32; 16];
        fill_ramp(&mut water, &water_stops);

        let life_stops = [r.bar_bg, r.pill_bg, mix(h.purple, r.bar_bg, 55), h.purple, r.accent2, r.accent, r.fg];
        let mut life = [0u32; 8];
        fill_ramp(&mut life, &life_stops);

        let sky_stops = [bg_deep_rgb, r.bar_bg, mix(h.blue, r.bar_bg, 16), mix(h.purple, r.pill_bg, 22)];
        let mut sky = [0u32; 8];
        fill_ramp(&mut sky, &sky_stops);

        Palette {
            bg_deep: pack(bg_deep_rgb),
            bg: pack(r.bar_bg),
            mid: pack(r.pill_bg),
            near: pack(r.popup_bg),
            raised: pack(r.raised),
            fg: pack(r.fg),
            fg_dim: pack(r.fg_dim),
            accent: pack(r.accent),
            accent2: pack(r.accent2),
            red: pack(h.red),
            orange: pack(h.orange),
            yellow: pack(h.yellow),
            green: pack(h.green),
            cyan: pack(h.cyan),
            blue: pack(h.blue),
            purple: pack(h.purple),
            fire,
            water,
            life,
            sky,
        }
    }
}

/// Interpolates `stops` evenly across `dst`.
fn fill_ramp(dst: &mut [u32], stops: &[Rgb]) {
    if dst.is_empty() || stops.is_empty() {
        return;
    }
    if dst.len() == 1 || stops.len() == 1 {
        dst.fill(pack(stops[0]));
        return;
    }
    let last_dst = dst.len() - 1;
    let segments = stops.len() - 1;
    for (i, slot) in dst.iter_mut().enumerate() {
        // Scaled position in `0 ..= segments * 100`.
        let scaled = i * segments * 100 / last_dst;
        let seg = (scaled / 100).min(segments - 1);
        let frac = (scaled - seg * 100).min(100) as u16;
        *slot = pack(mix(stops[seg + 1], stops[seg], frac));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::theme::presets::PRESETS;

    #[test]
    fn pack_writes_bgra_opaque_bytes() {
        assert_eq!(pack(Rgb(0x11, 0x22, 0x33)).to_ne_bytes(), [0x33, 0x22, 0x11, 0xff]);
    }

    #[test]
    fn every_builtin_preset_builds_a_valid_palette() {
        for preset in PRESETS {
            let p_dark = Palette::from_roles(&preset.dark);
            assert_eq!(p_dark.fire[0], p_dark.bg);
            assert_eq!(p_dark.fire[15], p_dark.fg);
            if let Some(light) = &preset.light {
                let p_light = Palette::from_roles(light);
                assert_eq!(p_light.fire[0], p_light.bg);
                assert_eq!(p_light.life[7], p_light.fg);
            }
        }
    }
}
