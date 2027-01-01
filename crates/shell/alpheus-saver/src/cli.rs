//! Command-line parser for `alpheus-saver`.

use std::ffi::OsString;

use crate::banner::Banner;
use crate::scenes::{SCENE_IDS, SceneKind};

pub const DEFAULT_FPS: u32 = 30;
pub const MIN_FPS: u32 = 1;
pub const MAX_FPS: u32 = 60;

pub const DEFAULT_PIXEL_SIZE: u32 = 3;
pub const MIN_PIXEL_SIZE: u32 = 1;
pub const MAX_PIXEL_SIZE: u32 = 32;

pub const MIN_CYCLE_SECS: u32 = 5;
pub const MAX_CYCLE_SECS: u32 = 3600;

/// What `alpheus-saver` should run after parsing arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Run(Options),
    List,
    Help,
}

/// Validated runtime options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Chosen scene, or `None` when `--scene random` was requested.
    pub scene: Option<SceneKind>,
    pub fps: u32,
    pub pixel_size: u32,
    pub clock: bool,
    pub preview: bool,
    /// Optional automatic scene rotation interval in seconds.
    pub cycle_secs: Option<u32>,
    /// Optional custom `--text` wordmark for `beams` (overrides `saver.txt`).
    pub text: Option<Banner>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            scene: Some(SceneKind::Aurora),
            fps: DEFAULT_FPS,
            pixel_size: DEFAULT_PIXEL_SIZE,
            clock: false,
            preview: false,
            cycle_secs: None,
            text: None,
        }
    }
}

/// Usage text printed for `-h` / `--help`.
pub const USAGE: &str = "\
alpheus-saver — theme-aware generative Wayland screensaver

Usage:
  alpheus-saver [--scene <name|random>] [--fps N] [--pixel-size N] [--cycle SEC] [--text TEXT] [--clock] [--preview]
  alpheus-saver --list
  alpheus-saver -h | --help

Options:
  --scene <name>        Scene to run (default: aurora; or random)
  --fps <1..60>         Frame rate in Hz (default: 30)
  --pixel-size <1..32>  Logical pixel block size (default: 3)
  --cycle <5..3600>     Automatically advance to the next scene every N seconds
  --text <TEXT>         Custom banner text for `beams` (overrides ~/.config/alpheus/saver.txt)
  --clock               Show a subtle pixel-art clock overlay
  --preview             Interactive preview (Left/Right/Space: scene, c: clock, +/-: pixel size, Esc/q: quit)
  --list                Print available scenes and exit
  -h, --help            Show this help text";

/// Parses command-line arguments (excluding `argv[0]`).
pub fn parse<I>(args: I) -> Result<Action, &'static str>
where
    I: IntoIterator<Item = OsString>,
{
    let mut iter = args.into_iter();
    let mut opts = Options::default();
    let mut list = false;
    let mut help = false;

    while let Some(raw) = iter.next() {
        let Some(arg) = raw.to_str() else {
            return Err("invalid utf-8 argument");
        };
        if let Some(val) = arg.strip_prefix("--scene=") {
            opts.scene = parse_scene(val)?;
        } else if let Some(val) = arg.strip_prefix("--fps=") {
            opts.fps = parse_bounded(val, MIN_FPS, MAX_FPS, "fps out of range")?;
        } else if let Some(val) = arg.strip_prefix("--pixel-size=") {
            opts.pixel_size = parse_bounded(val, MIN_PIXEL_SIZE, MAX_PIXEL_SIZE, "pixel-size out of range")?;
        } else if let Some(val) = arg.strip_prefix("--cycle=") {
            opts.cycle_secs = Some(parse_bounded(val, MIN_CYCLE_SECS, MAX_CYCLE_SECS, "cycle out of range")?);
        } else if let Some(val) = arg.strip_prefix("--text=") {
            opts.text = Some(Banner::from_text(val).ok_or("empty or invalid --text")?);
        } else {
            match arg {
                "-h" | "--help" => help = true,
                "--list" => list = true,
                "--clock" => opts.clock = true,
                "--preview" => opts.preview = true,
                "--scene" => {
                    let val = next_str(&mut iter, "missing value for --scene")?;
                    opts.scene = parse_scene(&val)?;
                }
                "--fps" => {
                    let val = next_str(&mut iter, "missing value for --fps")?;
                    opts.fps = parse_bounded(&val, MIN_FPS, MAX_FPS, "fps out of range")?;
                }
                "--pixel-size" => {
                    let val = next_str(&mut iter, "missing value for --pixel-size")?;
                    opts.pixel_size = parse_bounded(&val, MIN_PIXEL_SIZE, MAX_PIXEL_SIZE, "pixel-size out of range")?;
                }
                "--cycle" => {
                    let val = next_str(&mut iter, "missing value for --cycle")?;
                    opts.cycle_secs = Some(parse_bounded(&val, MIN_CYCLE_SECS, MAX_CYCLE_SECS, "cycle out of range")?);
                }
                "--text" => {
                    let val = next_str(&mut iter, "missing value for --text")?;
                    opts.text = Some(Banner::from_text(&val).ok_or("empty or invalid --text")?);
                }
                _ => return Err("unknown option"),
            }
        }
    }

    if help {
        return Ok(Action::Help);
    }
    if list {
        return Ok(Action::List);
    }
    Ok(Action::Run(opts))
}

fn next_str(iter: &mut impl Iterator<Item = OsString>, missing: &'static str) -> Result<String, &'static str> {
    let Some(raw) = iter.next() else {
        return Err(missing);
    };
    raw.into_string().map_err(|_| "invalid utf-8 argument")
}

fn parse_scene(name: &str) -> Result<Option<SceneKind>, &'static str> {
    if name.eq_ignore_ascii_case("random") {
        return Ok(None);
    }
    SceneKind::from_name(name).map(Some).ok_or("unknown scene")
}

fn parse_bounded(raw: &str, min: u32, max: u32, err: &'static str) -> Result<u32, &'static str> {
    let v: u32 = raw.parse().map_err(|_| err)?;
    if (min..=max).contains(&v) { Ok(v) } else { Err(err) }
}

/// Formats `--list` output.
pub fn format_scene_list() -> String {
    let mut out = String::new();
    for &(id, label) in SCENE_IDS {
        out.push_str(id);
        out.push('\t');
        out.push_str(label);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(xs: &[&str]) -> Vec<OsString> {
        xs.iter().map(OsString::from).collect()
    }

    #[test]
    fn defaults_run_aurora_at_30fps_pixel_size_3() {
        assert_eq!(parse(args(&[])), Ok(Action::Run(Options::default())));
    }

    #[test]
    fn parses_all_flags_and_equals_forms() {
        let got = parse(args(&["--scene=flow", "--fps", "30", "--pixel-size=8", "--cycle", "45", "--text=NIXOS", "--clock", "--preview"]));
        assert_eq!(
            got,
            Ok(Action::Run(Options {
                scene: Some(SceneKind::Flow),
                fps: 30,
                pixel_size: 8,
                clock: true,
                preview: true,
                cycle_secs: Some(45),
                text: Some(Banner::Word("NIXOS".into())),
            }))
        );
    }

    #[test]
    fn random_scene_sets_none() {
        let Ok(Action::Run(opts)) = parse(args(&["--scene", "random"])) else {
            panic!("expected Run");
        };
        assert_eq!(opts.scene, None);
    }

    #[test]
    fn help_and_list_take_precedence() {
        assert_eq!(parse(args(&["--list"])), Ok(Action::List));
        assert_eq!(parse(args(&["-h"])), Ok(Action::Help));
        assert_eq!(parse(args(&["--list", "--help"])), Ok(Action::Help));
    }

    #[test]
    fn rejects_out_of_bounds_and_unknown_inputs() {
        assert!(parse(args(&["--fps", "0"])).is_err());
        assert!(parse(args(&["--fps", "61"])).is_err());
        assert!(parse(args(&["--pixel-size", "0"])).is_err());
        assert!(parse(args(&["--pixel-size", "33"])).is_err());
        assert!(parse(args(&["--cycle", "4"])).is_err());
        assert!(parse(args(&["--cycle", "3601"])).is_err());
        assert!(parse(args(&["--text", "   "])).is_err());
        assert!(parse(args(&["--scene", "invalid"])).is_err());
        assert!(parse(args(&["--scene"])).is_err());
        assert!(parse(args(&["--nope"])).is_err());
    }
}
