//! Aesthetic procedural scenes and shared deterministic PRNG.

pub mod aurora;
pub mod beams;
pub mod blackhole;
pub mod boids;
pub mod bokeh;
pub mod chladni;
pub mod clock;
pub mod flipclock;
pub mod flow;
pub mod halftone;
pub mod hypercube;
pub mod lissajous;
pub mod metaballs;
pub mod mobius;
pub mod pendulum;
pub mod pipes;
pub mod prism;
pub mod radar;
pub mod ridges;
pub mod silk;
pub mod topo;
pub mod torus;
pub mod tunnel;
pub mod turing;
pub mod voronoi;
pub mod wordclock;

use crate::banner::Banner;
use crate::render::canvas::Canvas;
use crate::render::palette::Palette;

/// All built-in scene identifiers and human-readable labels, in `--preview` cycle order.
pub const SCENE_IDS: &[(&str, &str)] = &[
    ("radar", "Minimalist Lidar / Sonar sweep"),
    ("boids", "Starling murmuration flock"),
    ("tunnel", "Infinite curved hexagonal portal"),
    ("bokeh", "Raindrops on frosted bokeh glass"),
    ("silk", "Domain-warped liquid silk"),
    ("pendulum", "Pendulum wave harmonograph"),
    ("hypercube", "Rotating 4D tesseract"),
    ("mobius", "Wireframe 3D Mobius ribbon"),
    ("blackhole", "Gravitational lens & accretion disk"),
    ("chladni", "Acoustic Chladni sand resonance"),
    ("prism", "Optical prism & 7-hue dispersion"),
    ("wordclock", "Minimalist Swiss word clock"),
    ("aurora", "Fluid mesh-gradient aurora"),
    ("metaballs", "Liquid glass 3D metaballs"),
    ("halftone", "Kinetic dot-matrix wave field"),
    ("voronoi", "Frosted-glass Voronoi caustics"),
    ("topo", "Topographic contours"),
    ("flow", "Silk flow ribbons"),
    ("torus", "Bayer 3D torus"),
    ("ridges", "Horizon wave ridges"),
    ("beams", "Kinetic typography (beams / decrypt / blackhole / rain)"),
    ("turing", "Gray-Scott reaction-diffusion"),
    ("lissajous", "Phosphor CRT oscilloscope"),
    ("pipes", "Shaded geometric pipes"),
    ("flipclock", "Minimalist flip-clock"),
];

/// Enumeration of built-in scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneKind {
    Radar,
    Boids,
    Tunnel,
    Bokeh,
    Silk,
    Pendulum,
    Hypercube,
    Mobius,
    Blackhole,
    Chladni,
    Prism,
    Wordclock,
    Aurora,
    Metaballs,
    Halftone,
    Voronoi,
    Topo,
    Flow,
    Torus,
    Ridges,
    Beams,
    Turing,
    Lissajous,
    Pipes,
    Flipclock,
}

impl SceneKind {
    pub const ALL: [SceneKind; 25] = [
        SceneKind::Radar,
        SceneKind::Boids,
        SceneKind::Tunnel,
        SceneKind::Bokeh,
        SceneKind::Silk,
        SceneKind::Pendulum,
        SceneKind::Hypercube,
        SceneKind::Mobius,
        SceneKind::Blackhole,
        SceneKind::Chladni,
        SceneKind::Prism,
        SceneKind::Wordclock,
        SceneKind::Aurora,
        SceneKind::Metaballs,
        SceneKind::Halftone,
        SceneKind::Voronoi,
        SceneKind::Topo,
        SceneKind::Flow,
        SceneKind::Torus,
        SceneKind::Ridges,
        SceneKind::Beams,
        SceneKind::Turing,
        SceneKind::Lissajous,
        SceneKind::Pipes,
        SceneKind::Flipclock,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "radar" | "lidar" | "sonar" => Some(Self::Radar),
            "boids" | "flock" | "murmuration" => Some(Self::Boids),
            "tunnel" | "portal" | "hex" => Some(Self::Tunnel),
            "bokeh" | "bokeh-glass" | "drops" => Some(Self::Bokeh),
            "silk" | "ink" | "marble" => Some(Self::Silk),
            "pendulum" | "wave" | "harmonograph" => Some(Self::Pendulum),
            "hypercube" | "tesseract" | "4d" => Some(Self::Hypercube),
            "mobius" | "ribbon" => Some(Self::Mobius),
            "blackhole" | "gargantua" | "singularity" => Some(Self::Blackhole),
            "chladni" | "sand" | "acoustic" => Some(Self::Chladni),
            "prism" | "spectrum" | "refract" => Some(Self::Prism),
            "wordclock" | "qlock" | "words" => Some(Self::Wordclock),
            "aurora" | "mesh" => Some(Self::Aurora),
            "metaballs" | "liquid" | "lava" => Some(Self::Metaballs),
            "halftone" | "dots" | "nothing" => Some(Self::Halftone),
            "voronoi" | "caustics" | "glass" => Some(Self::Voronoi),
            "topo" | "contours" => Some(Self::Topo),
            "flow" | "drift" => Some(Self::Flow),
            "torus" | "donut" => Some(Self::Torus),
            "ridges" | "waves" => Some(Self::Ridges),
            "beams" | "omarchy" | "logo" | "decrypt" => Some(Self::Beams),
            "turing" | "coral" | "rd" => Some(Self::Turing),
            "lissajous" | "scope" | "oscilloscope" => Some(Self::Lissajous),
            "pipes" => Some(Self::Pipes),
            "flipclock" | "clock" => Some(Self::Flipclock),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Radar => "radar",
            Self::Boids => "boids",
            Self::Tunnel => "tunnel",
            Self::Bokeh => "bokeh",
            Self::Silk => "silk",
            Self::Pendulum => "pendulum",
            Self::Hypercube => "hypercube",
            Self::Mobius => "mobius",
            Self::Blackhole => "blackhole",
            Self::Chladni => "chladni",
            Self::Prism => "prism",
            Self::Wordclock => "wordclock",
            Self::Aurora => "aurora",
            Self::Metaballs => "metaballs",
            Self::Halftone => "halftone",
            Self::Voronoi => "voronoi",
            Self::Topo => "topo",
            Self::Flow => "flow",
            Self::Torus => "torus",
            Self::Ridges => "ridges",
            Self::Beams => "beams",
            Self::Turing => "turing",
            Self::Lissajous => "lissajous",
            Self::Pipes => "pipes",
            Self::Flipclock => "flipclock",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Radar => "LIDAR SWEEP",
            Self::Boids => "MURMURATION",
            Self::Tunnel => "HEX PORTAL",
            Self::Bokeh => "FROSTED BOKEH",
            Self::Silk => "LIQUID SILK",
            Self::Pendulum => "PENDULUM WAVE",
            Self::Hypercube => "4D TESSERACT",
            Self::Mobius => "MOBIUS RIBBON",
            Self::Blackhole => "EVENT HORIZON",
            Self::Chladni => "CHLADNI SAND",
            Self::Prism => "OPTICAL PRISM",
            Self::Wordclock => "WORD CLOCK",
            Self::Aurora => "MESH AURORA",
            Self::Metaballs => "LIQUID GLASS",
            Self::Halftone => "DOT MATRIX",
            Self::Voronoi => "GLASS CAUSTICS",
            Self::Topo => "TOPO CONTOURS",
            Self::Flow => "SILK FLOW",
            Self::Torus => "BAYER 3D TORUS",
            Self::Ridges => "HORIZON RIDGES",
            Self::Beams => "KINETIC BEAMS",
            Self::Turing => "TURING CORAL",
            Self::Lissajous => "CRT OSCILLOSCOPE",
            Self::Pipes => "GEOMETRIC PIPES",
            Self::Flipclock => "FLIP CLOCK",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn pick(seed: u64) -> Self {
        let idx = (Rng::new(seed).next_u64() as usize) % Self::ALL.len();
        Self::ALL[idx]
    }

    pub fn build(self, w: u16, h: u16, seed: u64, banner: &Banner) -> Box<dyn Scene> {
        let mut s: Box<dyn Scene> = match self {
            Self::Radar => Box::new(radar::Radar::default()),
            Self::Boids => Box::new(boids::Boids::default()),
            Self::Tunnel => Box::new(tunnel::Tunnel::default()),
            Self::Bokeh => Box::new(bokeh::Bokeh::default()),
            Self::Silk => Box::new(silk::Silk::default()),
            Self::Pendulum => Box::new(pendulum::Pendulum::default()),
            Self::Hypercube => Box::new(hypercube::Hypercube::default()),
            Self::Mobius => Box::new(mobius::Mobius::default()),
            Self::Blackhole => Box::new(blackhole::Blackhole::default()),
            Self::Chladni => Box::new(chladni::Chladni::default()),
            Self::Prism => Box::new(prism::Prism::default()),
            Self::Wordclock => Box::new(wordclock::Wordclock::default()),
            Self::Aurora => Box::new(aurora::Aurora::default()),
            Self::Metaballs => Box::new(metaballs::Metaballs::default()),
            Self::Halftone => Box::new(halftone::Halftone::default()),
            Self::Voronoi => Box::new(voronoi::Voronoi::default()),
            Self::Topo => Box::new(topo::Topo::default()),
            Self::Flow => Box::new(flow::Flow::default()),
            Self::Torus => Box::new(torus::Torus::default()),
            Self::Ridges => Box::new(ridges::Ridges::default()),
            Self::Beams => Box::new(beams::Beams::new(banner.clone())),
            Self::Turing => Box::new(turing::Turing::default()),
            Self::Lissajous => Box::new(lissajous::Lissajous::default()),
            Self::Pipes => Box::new(pipes::Pipes::default()),
            Self::Flipclock => Box::new(flipclock::Flipclock::default()),
        };
        s.resize(w, h, seed);
        s
    }
}

/// Pure, Wayland-free animation scene.
pub trait Scene {
    fn kind(&self) -> SceneKind;
    fn resize(&mut self, w: u16, h: u16, seed: u64);
    fn step(&mut self, dt_ms: u32);
    fn draw(&self, canvas: &mut Canvas, pal: &Palette);
}

/// Small deterministic xorshift64* generator (zero external crate).
#[derive(Debug, Clone, Copy)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform value in `0..bound` (0 when `bound == 0`).
    pub fn range(&mut self, bound: u32) -> u32 {
        if bound == 0 { 0 } else { self.next_u32() % bound }
    }

    /// Signed value in `min..=max`.
    pub fn range_i32(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        let span = (i64::from(max) - i64::from(min) + 1) as u32;
        min.saturating_add(self.range(span) as i32)
    }
}

/// Builds a runtime seed from the wall clock and process id (never cryptographic).
pub fn runtime_seed() -> u64 {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0u64, |d| d.as_nanos() as u64);
    nanos ^ (u64::from(std::process::id()).wrapping_mul(0x517C_C1B7_2722_0A95))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::theme::roles::Roles;

    #[test]
    fn every_scene_is_deterministic_and_survives_edge_sizes() {
        let pal = Palette::from_roles(&Roles::default());
        let banner = Banner::default();
        for kind in SceneKind::ALL {
            let mut a = kind.build(160, 90, 42, &banner);
            let mut b = kind.build(160, 90, 42, &banner);
            let mut ca = Canvas::new(160, 90);
            let mut cb = Canvas::new(160, 90);
            for _ in 0..20 {
                a.step(33);
                b.step(33);
            }
            a.draw(&mut ca, &pal);
            b.draw(&mut cb, &pal);
            if !matches!(kind, SceneKind::Flipclock | SceneKind::Wordclock) {
                assert_eq!(ca.pixels(), cb.pixels(), "scene {} not deterministic", kind.id());
            }

            // Edge dimensions & abrupt resize never panic.
            for &(w, h) in &[(1, 1), (12, 8), (320, 180)] {
                a.resize(w, h, 99);
                let mut c = Canvas::new(w, h);
                for _ in 0..4 {
                    a.step(33);
                }
                a.draw(&mut c, &pal);
            }
        }
    }

    #[test]
    fn scene_cycle_wraps_both_ways() {
        let mut k = SceneKind::Aurora;
        for _ in 0..SceneKind::ALL.len() {
            k = k.next();
        }
        assert_eq!(k, SceneKind::Aurora);
        assert_eq!(k.prev().next(), SceneKind::Aurora);
    }
}
