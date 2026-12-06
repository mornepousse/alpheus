//! The outside piece, measured in the disposable sway and never budgeted (it is not ours): swaybg
//! on the images the drawn wallpaper is kept against. The figures go to `docs/features/wallpaper.md`.
//! A tool that is not on the PATH skips the test, never fails it.

use super::*;
use common::{Sway, skip};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Where `program` is on `path`, if anywhere (the first executable file of that name).
fn find_in_path(program: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path).map(|dir| dir.join(program)).find(|p| p.is_file())
}

fn on_path(program: &str) -> bool {
    find_in_path(program, &std::env::var_os("PATH").unwrap_or_default()).is_some()
}

/// A process this test started on THIS sway: its own group, killed with the test (PDEATHSIG), and
/// killed and reaped by its own PID on drop. The environment is cleared, the display is the sway's.
struct Outside {
    child: Child,
}

impl Outside {
    fn start(sway: &Sway, program: &str, args: &[&std::ffi::OsStr]) -> Outside {
        assert!(sway.runtime.join(&sway.wayland).exists(), "this test's compositor socket is not there");
        let err = std::fs::File::create(sway.runtime.join(format!("{program}.err"))).expect("the stderr file");
        let mut command = Command::new(program);
        command
            .args(args)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &sway.runtime)
            .env("XDG_RUNTIME_DIR", &sway.runtime)
            .env("WAYLAND_DISPLAY", &sway.wayland)
            .stdin(Stdio::null())
            .stdout(err.try_clone().expect("the stdout file"))
            .stderr(err)
            .process_group(0);
        // SAFETY: the closure runs in the child between fork and exec and makes one async-signal-safe
        // syscall (prctl), as the sway harness does: the tool dies with the test.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        Outside { child: command.spawn().unwrap_or_else(|e| panic!("{program}: {e}")) }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }

    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn a_tool_off_the_path_is_not_found() {
    assert!(find_in_path("alpheus-no-such-tool", &std::env::var_os("PATH").unwrap_or_default()).is_none());
    assert!(find_in_path("sh", std::ffi::OsStr::new("/nonexistent")).is_none());
}

/// swaybg on the images the daemon's own `wallpaper_set_4k_png` and `wallpaper_set_4k_jpeg` set
/// (`common::images`, a 1920 x 1080 output): the comparison the drawn wallpaper is kept against.
/// Its CPU from the spawn to two seconds later; one `cpu swaybg` line each, no budget.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_swaybg_on_the_drawn_images() {
    require_release(cfg!(debug_assertions));
    if !on_path("swaybg") {
        skip("wallpaper_swaybg_on_the_drawn_images", "swaybg is not on the PATH");
        return;
    }
    let images = [("PNG", "wall.png", common::images::png_4k()), ("JPEG", "wall.jpg", common::images::jpeg(3840, 2160, 2, false))];
    for (what, file, bytes) in images {
        let sway = Sway::start(&format!("cpu-swaybg-{what}"), 1);
        sway.command("output HEADLESS-1 mode --custom 1920x1080");
        let image = sway.runtime.join(file);
        std::fs::write(&image, bytes).expect("the fixture");
        let mut setter = Outside::start(&sway, "swaybg", &[std::ffi::OsStr::new("-m"), "fill".as_ref(), "-i".as_ref(), image.as_os_str()]);
        let sampler = common::cpu::Sampler::start_at_spawn(setter.pid());
        std::thread::sleep(Duration::from_secs(2));
        let g = sampler.stop();
        assert!(setter.alive(), "swaybg exited: {:?}", std::fs::read_to_string(sway.runtime.join("swaybg.err")));
        let shown = sway.screenshot("HEADLESS-1").and_then(|s| s.at(960, 540)).is_some_and(|p| p != [0, 0, 0]);
        assert!(shown, "swaybg {what}: the image was not on the screen");
        eprintln!("cpu swaybg {what}: cpu {:.1} ms, burst {:.1} ms", g.cpu.as_secs_f64() * 1e3, g.burst.as_secs_f64() * 1e3);
    }
}
