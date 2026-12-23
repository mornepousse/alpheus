//! Tests of the real launcher (`run/tools/process_launcher.rs`) on harmless programs.

use super::hand_over::argv;
use crate::run::tools::launcher::Launcher;
use crate::run::tools::newt::NEWT_PALETTE;
use crate::run::tools::process_launcher::ProcessLauncher;

// Real launcher: only `sh` (no session tool).
#[test]
fn the_real_launcher_is_the_one_configured() {
    let mut l = ProcessLauncher::new(None);
    assert_eq!(l.run(&argv("sh -c true")), Ok(()));
    assert!(l.run(&["sh".into(), "-c".into(), "exit 4".into()]).unwrap_err().contains("4"));
    assert_eq!(l.run(&argv("alpheus-nonexistent-program")), Err("alpheus-nonexistent-program not found".into()));
}

#[test]
fn alpheus_survives_the_tool_s_ctrl_c() {
    // Ctrl+C in the tool sends SIGINT to the whole foreground group,
    // alpheus included. Simulated here: the tool kills its parent with
    // SIGINT. Without protection, the whole test binary would die.
    let mut l = ProcessLauncher::new(None);
    let r = l.run(&["sh".into(), "-c".into(), "kill -INT $PPID; sleep 0.2".into()]);
    assert_eq!(r, Ok(()));
}

#[test]
fn the_real_launcher_hands_the_palette_to_the_tool() {
    let mut l = ProcessLauncher::new(Some(NEWT_PALETTE));
    let script = r#"[ "$NEWT_COLORS" = "$1" ]"#;
    assert_eq!(l.run(&["sh".into(), "-c".into(), script.into(), "sh".into(), NEWT_PALETTE.into()]), Ok(()));
}

#[test]
fn a_launcher_without_palette_sets_nothing() {
    // The child must not see the palette: the launcher adds nothing (a palette the developer
    // exports identically would be the one false alarm).
    let mut l = ProcessLauncher::new(None);
    let script = r#"[ "${NEWT_COLORS-unset}" != "$1" ]"#;
    assert_eq!(l.run(&["sh".into(), "-c".into(), script.into(), "sh".into(), NEWT_PALETTE.into()]), Ok(()));
}
