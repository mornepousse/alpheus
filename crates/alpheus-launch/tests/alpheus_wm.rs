//! `alpheus-wm`, the default workspace and focus command (docs/compositors.md, "External
//! commands"), run by `/bin/sh` with a cleared environment and a PATH holding only fake
//! `swaymsg`, `hyprctl`, `niri` and `mmsg`: each fake writes its arguments to a log, one call per
//! line, the arguments joined by `|`. No real compositor client is ever reachable.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// A scratch folder with the four fakes, removed on drop.
struct Rig {
    dir: PathBuf,
}

/// Each fake logs `<name>|<arg>|<arg>…`. `hyprctl` answers `ok`, except to the classic form when
/// `HYPR_LUA` is set (a Lua configuration) and to everything when `HYPR_REFUSE` is set; `mmsg`
/// answers `{"success":true}` unless `MANGO_REFUSE` is set (and exits 0 either way, as mmsg does).
const FAKE: &str = r#"#!/bin/sh
line=${0##*/}
for a in "$@"; do line="$line|$a"; done
printf '%s\n' "$line" >> "$WM_LOG"
case "${0##*/}" in
  hyprctl)
    if [ -n "${HYPR_REFUSE:-}" ]; then echo 'error: refused'; exit 0; fi
    case "$2" in hl.*) echo ok ;; *) if [ -n "${HYPR_LUA:-}" ]; then echo 'error: lua config'; else echo ok; fi ;; esac ;;
  mmsg)
    if [ -n "${MANGO_REFUSE:-}" ]; then echo '{"success":false}'; else echo '{"success":true}'; fi ;;
esac
exit 0
"#;

impl Rig {
    fn new() -> Rig {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("alpheus-wm-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        for tool in ["swaymsg", "hyprctl", "niri", "mmsg"] {
            let p = dir.join("bin").join(tool);
            std::fs::write(&p, FAKE).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Rig { dir }
    }

    /// Runs the script with `env` as the session's whole environment: (exit code, calls logged).
    fn run(&self, env: &[(&str, &str)], args: &[&str]) -> (i32, Vec<String>) {
        let log = self.dir.join("log");
        let _ = std::fs::remove_file(&log);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("alpheus-wm");
        let status = Command::new("/bin/sh")
            .arg(&script)
            .args(args)
            .env_clear()
            .env("PATH", self.dir.join("bin"))
            .env("WM_LOG", &log)
            .envs(env.iter().copied())
            .status()
            .unwrap();
        let calls = std::fs::read_to_string(&log).map(|t| t.lines().map(String::from).collect()).unwrap_or_default();
        (status.code().unwrap(), calls)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const SWAY: (&str, &str) = ("SWAYSOCK", "/run/user/1000/sway-ipc.sock");
const HYPR: (&str, &str) = ("HYPRLAND_INSTANCE_SIGNATURE", "abc");
const NIRI: (&str, &str) = ("NIRI_SOCKET", "/run/user/1000/niri.sock");
const MANGO: (&str, &str) = ("MANGO_INSTANCE_SIGNATURE", "/run/user/1000/mango-1.sock");

#[test]
fn sway_goes_to_a_numbered_or_a_named_workspace() {
    let r = Rig::new();
    assert_eq!(r.run(&[SWAY], &["workspace", "3", "DP-1"]), (0, vec!["swaymsg|-q|--|workspace number 3".into()]));
    assert_eq!(r.run(&[SWAY], &["workspace", "name:web"]), (0, vec!["swaymsg|-q|--|workspace \"web\"".into()]));
}

#[test]
fn hyprland_tries_the_classic_form_then_the_lua_one() {
    let r = Rig::new();
    assert_eq!(r.run(&[HYPR], &["workspace", "3", "DP-1"]), (0, vec!["hyprctl|dispatch|workspace|3".into()]));
    assert_eq!(
        r.run(&[HYPR, ("HYPR_LUA", "1")], &["workspace", "name:web"]),
        (0, vec!["hyprctl|dispatch|workspace|name:web".into(), "hyprctl|dispatch|hl.dsp.focus({ workspace = \"name:web\" })".into()])
    );
    let (code, calls) = r.run(&[HYPR, ("HYPR_REFUSE", "1")], &["workspace", "3"]);
    assert_eq!((code, calls.len()), (1, 2), "both forms refused: a failure, not a silent 0");
}

#[test]
fn niri_and_mango_focus_the_output_first() {
    let r = Rig::new();
    assert_eq!(
        r.run(&[NIRI], &["workspace", "2", "DP-1"]),
        (0, vec!["niri|msg|action|focus-monitor|DP-1".into(), "niri|msg|action|focus-workspace|2".into()])
    );
    assert_eq!(r.run(&[NIRI], &["workspace", "2"]), (0, vec!["niri|msg|action|focus-workspace|2".into()]));
    assert_eq!(
        r.run(&[MANGO], &["workspace", "3", "DP-1"]),
        (0, vec!["mmsg|dispatch|focusmon,DP-1".into(), "mmsg|dispatch|view,3,0".into()])
    );
}

#[test]
fn a_mango_refusal_is_a_failure_and_stops_there() {
    let r = Rig::new();
    assert_eq!(r.run(&[MANGO, ("MANGO_REFUSE", "1")], &["workspace", "3", "DP-1"]), (1, vec!["mmsg|dispatch|focusmon,DP-1".into()]));
}

#[test]
fn each_compositor_focuses_a_window_by_its_selector() {
    let r = Rig::new();
    assert_eq!(r.run(&[SWAY], &["focus-window", "id:7"]), (0, vec!["swaymsg|-q|--|[con_id=7] focus".into()]));
    assert_eq!(r.run(&[NIRI], &["focus-window", "id:7"]), (0, vec!["niri|msg|action|focus-window|--id|7".into()]));
    assert_eq!(r.run(&[MANGO], &["focus-window", "id:7"]), (0, vec!["mmsg|dispatch|focusid|client,7".into()]));
    assert_eq!(r.run(&[HYPR], &["focus-window", "address:0x55d1aF"]), (0, vec!["hyprctl|dispatch|focuswindow|address:0x55d1aF".into()]));
}

#[test]
fn a_reference_of_the_wrong_shape_reaches_no_compositor() {
    let r = Rig::new();
    for (env, args) in [
        (SWAY, ["workspace", "name:a\"b"]),
        (SWAY, ["workspace", "web"]),
        (HYPR, ["workspace", "name:x\" }) os.exit() --"]),
        (NIRI, ["workspace", "two"]),
        (MANGO, ["workspace", "name:web"]),
        (SWAY, ["focus-window", "id:7;exit"]),
        (HYPR, ["focus-window", "address:0xzz"]),
        (HYPR, ["focus-window", "id:7"]),
        (NIRI, ["focus-window", "address:0x1"]),
    ] {
        assert_eq!(r.run(&[env], &args), (2, vec![]), "{env:?} {args:?}");
    }
    assert_eq!(r.run(&[MANGO], &["workspace", "3", "DP,1"]), (2, vec![]), "a comma would split Mango's arguments");
}

#[test]
fn without_a_known_compositor_nothing_runs_and_the_exit_says_so() {
    let r = Rig::new();
    assert_eq!(r.run(&[], &["workspace", "3", "DP-1"]), (2, vec![]));
    assert_eq!(r.run(&[], &["focus-window", "id:7"]), (2, vec![]));
    assert_eq!(r.run(&[("SWAYSOCK", "")], &["workspace", "3"]), (2, vec![]), "an empty variable counts as unset");
}

#[test]
fn detection_follows_the_daemons_order() {
    let r = Rig::new();
    let (_, calls) = r.run(&[NIRI, MANGO, HYPR, SWAY], &["workspace", "3"]);
    assert!(calls[0].starts_with("swaymsg|"), "{calls:?}");
    let (_, calls) = r.run(&[NIRI, MANGO, HYPR], &["workspace", "3"]);
    assert!(calls[0].starts_with("hyprctl|"), "{calls:?}");
    let (_, calls) = r.run(&[NIRI, MANGO], &["workspace", "3"]);
    assert!(calls[0].starts_with("mmsg|"), "{calls:?}");
}

#[test]
fn a_wrong_usage_is_exit_two() {
    let r = Rig::new();
    for args in [&[][..], &["workspace"], &["workspace", "1", "DP-1", "x"], &["focus-window"], &["move", "1"]] {
        assert_eq!(r.run(&[SWAY], args), (2, vec![]), "{args:?}");
    }
}
