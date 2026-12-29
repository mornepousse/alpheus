//! Mechanically checked guardrails (docs/SCOPE.md): only the listed
//! commands are launched; nothing talks to the compositor directly, and
//! nothing touches turning displays off.

use alpheus_center::app::center::tabs::settings::settings_op::SettingsOp;
use alpheus_center::backends::set::Backends;
use alpheus_center::exec::fake::FakeExecutor;
use alpheus_center::run::worker::domain::Domain;
use alpheus_center::run::worker::fetch::fetch;
use alpheus_center::run::worker::op::Op;
use alpheus_center::run::worker::perform::perform;
use alpheus_common::settings::keys::page::Page;
use alpheus_ipc::backends::network::wifi::enter_owned::WifiEnterOwned;
use alpheus_ipc::backends::power::action::PowerAction;
use alpheus_ipc::backends::sound::node_ref::NodeRef;
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::displays::step::Step;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ALLOWED: [&str; 11] = [
    "wpctl",
    "brightnessctl",
    "nmcli",
    "bluetoothctl",
    "powerprofilesctl",
    "alpheus-lock",
    "systemctl",
    "journalctl",
    "coredumpctl",
    "systemd-analyze",
    "rfkill",
];

/// The bug report's clipboard program, read from the config's default rather than spelled here: the
/// daemon's guardrail keeps its name out of every test file, so that no test can start it by hand.
fn copy_program() -> alpheus_common::exec::argv::Argv {
    alpheus_center::config::diagnostics::DiagnosticsConfig::default().copy.unwrap()
}

/// The only `systemctl` lines the TUI's executor may run: the two power actions, the
/// diagnostics' reads, and the two user-unit actions (`--` before the unit, `--no-block` for the
/// restart). System-unit actions never reach the executor: they run in the TUI's own window.
fn systemctl_line_is_allowed(line: &str) -> bool {
    if ["systemctl reboot", "systemctl poweroff"].contains(&line) {
        return true;
    }
    let rest = line.strip_prefix("systemctl ").unwrap_or("");
    let user = rest.strip_prefix("--user ");
    let (scoped, body) = (user.is_some(), user.unwrap_or(rest));
    let unit_action = |prefix: &str| body.strip_prefix(prefix).is_some_and(|u| !u.is_empty() && !u.contains(' '));
    match body {
        "list-units --failed --output=json --no-pager"
        | "list-units --type=service --all --output=json --no-pager"
        | "show --property=Id,NRestarts,ActiveState,SubState --no-pager *.service" => true,
        "show-environment" => scoped,
        "--version" => !scoped,
        _ => scoped && (unit_action("--no-block restart -- ") || unit_action("reset-failed -- ")),
    }
}

/// The diagnostics backend's reads and actions, all of them, on the fake executor.
fn exercise_diagnostics(b: &Backends) {
    use alpheus_center::backends::diagnostics::unit_action::UnitAction;
    use alpheus_center::diagnostics::query::JournalQuery;
    use alpheus_center::diagnostics::query::scope::Scope;
    use alpheus_ipc::diagnostics::query::preset::Preset;
    for scope in [Scope::System, Scope::User] {
        let _ = b.diagnostics.failed(scope);
        let _ = b.diagnostics.restarts(scope, 3);
        let _ = b.diagnostics.service_units(scope);
    }
    let _ = b.diagnostics.crashes();
    let _ = b.diagnostics.boot_time();
    let _ = b.diagnostics.blame(15);
    let _ = b.diagnostics.critical_chain(60);
    let _ = b.diagnostics.session_env(&["WAYLAND_DISPLAY"]);
    let _ = b.diagnostics.systemd_version();
    for preset in Preset::ALL {
        let mut q = JournalQuery::new(preset, 500);
        if preset == Preset::ServiceLogs {
            q.unit = Some((Scope::User, "-.mount".into()));
        }
        let _ = b.diagnostics.journal(&q);
        q.after_cursor = Some("s=1;i=1".into());
        let _ = b.diagnostics.journal(&q);
    }
    let _ = b.diagnostics.user_action(UnitAction::Restart, "-.mount");
    let _ = b.diagnostics.user_action(UnitAction::ResetFailed, "example-sync.service");
    let _ = b.diagnostics.copy(&copy_program(), "report");
    let _ = b.diagnostics.report("Mango", 3);
}

#[test]
fn every_launched_command_is_on_the_allowlist() {
    let fake = Arc::new(FakeExecutor::new());
    // The displays ask the daemon's socket in the runtime directory: one that does not exist here,
    // so they reach no daemon (never the session's), and run no command.
    let runtime = std::env::temp_dir().join(format!("alpheus-guardrails-{}-no-runtime", std::process::id()));
    let mut b = Backends::system_isolated(fake.clone(), runtime.clone());
    // The session commands' programs are looked up before they start: stubs on a $PATH of their own.
    let bin = stub_bin("guardrails-bin");
    b.power = session_power(&fake, runtime, &bin);
    for d in Domain::ALL {
        let _ = fetch(&b, d);
    }
    let ops = [
        Op::SetVolume(NodeRef::DefaultSink, 50),
        Op::SetVolume(NodeRef::Id(64), 50),
        Op::SetDefault(64),
        Op::ToggleMute(NodeRef::Id(64)),
        Op::ToggleMute(NodeRef::DefaultSink),
        Op::ToggleMute(NodeRef::DefaultSource),
        Op::SetBrightness(50),
        Op::SetWifi(true),
        Op::SetWifi(false),
        Op::SetBluetooth(true),
        Op::SetBluetooth(false),
        Op::BtConnect { mac: "00:11:22:33:44:55".into(), on: true },
        Op::BtConnect { mac: "00:11:22:33:44:55".into(), on: false },
        // A malformed address runs nothing: its refusal is the backend's.
        Op::BtConnect { mac: "-h".into(), on: true },
        Op::SetAirplane(true),
        Op::SetAirplane(false),
        Op::Vpn { uuid: "11111111-2222-4333-8444-555555555555".into(), up: true },
        Op::Vpn { uuid: "11111111-2222-4333-8444-555555555555".into(), up: false },
        Op::SetDnd(true),
        Op::SetDnd(false),
        Op::SetDndUntil(alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd::For(1800)),
        Op::SetDndUntil(alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd::Until(1_763_229_600)),
        Op::SetKbd("tpacpi::kbd_backlight".into(), 1),
        Op::SetKbd("tpacpi::kbd_backlight".into(), 0),
        Op::ToggleKeepAwake { now_on: true },
        Op::ToggleNightLight { now_on: true },
        Op::SetProfile("balanced".into()),
        Op::TryDisplays(Plan { steps: vec![Step { output: "eDP-1".into(), active: None }] }),
        Op::KeepDisplays,
        Op::RevertDisplays,
        Op::BatteryAsk(true),
        Op::WifiEnter(WifiEnterOwned::Disconnect { uuid: UUID.into() }),
        Op::WifiEnter(WifiEnterOwned::Saved { uuid: UUID.into() }),
        Op::WifiEnter(WifiEnterOwned::Open { ssid: "Example".into() }),
        Op::WifiRescan,
        Op::WifiShare(vec![format!("/opt/alpheus/{}", alpheus_ipc::radios::wifi_qr::PROGRAM), "--uuid".into(), UUID.into()]),
        // The default configuration has no `[[power.entry]]` row: the refusal is the backend's.
        Op::PowerEntry(0),
        // The settings go to the daemon's socket (none here): they launch no command, whatever the key.
        Op::Settings(SettingsOp::Set { key: "height", value: "30".into() }),
        Op::Settings(SettingsOp::Check { key: "modules", value: "[]".into() }),
        Op::Settings(SettingsOp::Reset("height")),
        Op::Settings(SettingsOp::ResetPage(Page::Bar)),
        Op::Settings(SettingsOp::Toml(Page::Bar)),
        Op::Settings(SettingsOp::Apps),
    ];
    for op in ops.into_iter().chain(PowerAction::ALL.map(Op::Power)) {
        let _ = perform(&b, &op);
    }
    exercise_diagnostics(&b);
    let calls = fake.calls();
    // A floor, not a count: 17 calls before the diagnostics (the displays make no `wm-set` call),
    // plus at least 30 from them (the diagnostics' reads, journal reads, two actions and the copy).
    assert!(calls.len() >= 17 + 30, "{calls:?}");
    let mut reached = std::collections::BTreeSet::new();
    for c in &calls {
        let prog = c.split(' ').next().unwrap();
        reached.insert(prog);
        let share = prog.ends_with(&format!("/{}", alpheus_ipc::radios::wifi_qr::PROGRAM));
        if share {
            assert_eq!(c, &format!("{prog} --uuid {UUID}"), "the QR program takes the connection's uuid only");
        }
        assert!(ALLOWED.contains(&prog) || prog == copy_program().program() || share, "command off the list: {c}");
        assert!(!c.to_lowercase().contains("dpms"), "turning a display off is forbidden: {c}");
        if prog == "systemctl" {
            assert!(systemctl_line_is_allowed(c), "systemctl line off the list: {c}");
        }
        match prog {
            "journalctl" => {
                assert!(c.starts_with("journalctl -o json --output-fields="), "{c}");
                // The bug report and the view never ask for a command line, an environment or an id.
                assert!(
                    !c.contains("_CMDLINE") && !c.contains("_BOOT_ID") && !c.contains("_MACHINE_ID") && !c.contains("_HOSTNAME"),
                    "{c}"
                );
            }
            "bluetoothctl" => assert!(
                [
                    "bluetoothctl show",
                    "bluetoothctl devices Connected",
                    "bluetoothctl devices Paired",
                    "bluetoothctl power on",
                    "bluetoothctl power off",
                    "bluetoothctl connect 00:11:22:33:44:55",
                    "bluetoothctl disconnect 00:11:22:33:44:55",
                ]
                .contains(&c.as_str()),
                "{c}"
            ),
            "nmcli" => assert!(nmcli_line_is_allowed(c), "nmcli line off the list: {c}"),
            "alpheus-lock" => assert_eq!(c, "alpheus-lock"),
            "brightnessctl" => assert!(
                c == "brightnessctl -m --class=backlight info"
                    || (c.starts_with("brightnessctl --class=backlight set ") && c.ends_with('%'))
                    || c.starts_with("brightnessctl --class=leds --device=tpacpi::kbd_backlight set "),
                "{c}"
            ),
            "rfkill" => assert!(c == "rfkill block wlan bluetooth wwan" || c == "rfkill unblock wlan bluetooth wwan", "{c}"),
            "coredumpctl" => assert_eq!(c, "coredumpctl list --json=short --no-pager --reverse --since=-7d -n 20"),
            "systemd-analyze" => {
                assert!(
                    ["systemd-analyze time --no-pager", "systemd-analyze blame --no-pager", "systemd-analyze critical-chain --no-pager"]
                        .contains(&c.as_str()),
                    "{c}"
                );
            }
            p if p == copy_program().program() => assert_eq!(c, p, "the report goes on its standard input, never an argument"),
            _ => {}
        }
    }
    // The other direction: a retired tool's permission would stay open unseen.
    for entry in ALLOWED {
        assert!(reached.contains(entry), "entry never used: {entry}");
    }
}

/// A directory holding an executable stub for each default session command's program.
fn stub_bin(name: &str) -> alpheus_common::temp_path::TempPath {
    use std::os::unix::fs::PermissionsExt;
    let bin = alpheus_common::temp_path::TempPath::dir(&format!("{name}-{}", std::process::id()));
    for program in ["alpheus-lock", "systemctl"] {
        std::fs::write(bin.join(program), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join(program), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

fn session_power(fake: &Arc<FakeExecutor>, runtime: PathBuf, bin: &Path) -> Arc<dyn alpheus_center::backends::power::perform::Power> {
    let commands = alpheus_ipc::backends::power::session_commands::SessionCommands::default();
    Arc::new(alpheus_center::backends::power::SessionPower::new(fake.clone(), commands, runtime, vec![bin.to_path_buf()]))
}

/// Under systemd's user manager the session operations start in a scope: the line is exactly the
/// `systemd-run` prefix followed by a command of the allowlist, never anything else.
#[test]
fn the_session_commands_in_a_scope_are_still_on_the_allowlist() {
    let runtime = alpheus_common::temp_path::TempPath::dir("guardrails-systemd-runtime");
    std::fs::create_dir_all(runtime.join("systemd")).unwrap();
    std::fs::write(runtime.join("systemd/private"), "").unwrap();
    let bin = stub_bin("guardrails-scope-bin");
    let prefix = format!("{} ", alpheus_common::exec::scope::SYSTEMD_RUN.join(" "));
    let fake = Arc::new(FakeExecutor::new());
    for inner in ["alpheus-lock", "systemctl reboot", "systemctl poweroff"] {
        fake.ok(&format!("{prefix}{inner}"), "");
    }
    let power = session_power(&fake, runtime.to_path_buf(), &bin);
    for a in PowerAction::ALL {
        let _ = power.perform(a);
    }
    let _ = power.entry(0);
    let calls = fake.calls();
    assert_eq!(calls.len(), 3, "the lock, the reboot and the power off, each once and not bare: {calls:?}");
    for c in &calls {
        let inner = c.strip_prefix(&prefix).unwrap_or_else(|| panic!("not in a scope: {c}"));
        let prog = inner.split(' ').next().unwrap();
        assert!(ALLOWED.contains(&prog), "command off the list: {c}");
        match prog {
            "alpheus-lock" => assert_eq!(inner, "alpheus-lock"),
            "systemctl" => assert!(systemctl_line_is_allowed(inner), "systemctl line off the list: {c}"),
            _ => panic!("a session command that is neither the locker nor systemctl: {c}"),
        }
    }
}

const UUID: &str = "11111111-2222-4333-8444-555555555555";

/// Every line the control center sends nmcli, whole: the uuid and the SSID are the only free words.
fn nmcli_line_is_allowed(c: &str) -> bool {
    [
        "nmcli -t radio wifi",
        "nmcli radio wifi on",
        "nmcli radio wifi off",
        "nmcli -t -f NAME,TYPE,DEVICE connection show --active",
        "nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show",
        "nmcli -t -f UUID,TYPE connection show",
        "nmcli -t -f CONNECTIVITY general",
        "nmcli device wifi rescan",
        "nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan no",
        "nmcli connection up uuid 11111111-2222-4333-8444-555555555555",
        "nmcli connection down uuid 11111111-2222-4333-8444-555555555555",
        "nmcli device wifi connect Example",
    ]
    .contains(&c)
}

#[test]
fn the_systemctl_line_rule_itself_bites() {
    for good in [
        "systemctl --user --no-block restart -- -.mount",
        "systemctl --user reset-failed -- example-sync.service",
        "systemctl --user show-environment",
        "systemctl --version",
        "systemctl list-units --failed --output=json --no-pager",
        "systemctl --user list-units --failed --output=json --no-pager",
    ] {
        assert!(systemctl_line_is_allowed(good), "{good}");
    }
    for bad in [
        "systemctl --user restart example-app.service",
        "systemctl --user --no-block restart example-app.service",
        "systemctl restart -- example-app.service",
        "systemctl --user --no-block restart -- ",
        "systemctl --user --no-block restart -- a b",
        "systemctl --user stop -- example-app.service",
        "systemctl --user start -- example-app.service",
        "systemctl --user set-environment A=b",
        "systemctl --user import-environment WAYLAND_DISPLAY",
        "systemctl show-environment",
        "systemctl --user --version",
        "systemctl daemon-reload",
    ] {
        assert!(!systemctl_line_is_allowed(bad), "{bad}");
    }
}

/// Source guardrail: the code that builds `systemctl` arguments never spells a verb that starts,
/// stops, enables, masks or kills a unit, nor one that changes the environment. The
/// fix text the tab shows for a check is a string for the eyes, not an argument, and lives in
/// the user's config, never in these files.
#[test]
fn systemctl_never_starts_stops_or_changes_the_environment() {
    const VERBS: [&str; 17] = [
        "start",
        "stop",
        "enable",
        "disable",
        "mask",
        "unmask",
        "kill",
        "isolate",
        "reload",
        "try-restart",
        "reload-or-restart",
        "daemon-reload",
        "edit",
        "set-environment",
        "unset-environment",
        "import-environment",
        "link",
    ];
    let mut files = Vec::new();
    for krate in ["alpheus", "alpheus-center", "alpheus-common", "alpheus-ipc"] {
        rs_files(&alpheus_common::workspace::crate_dir(krate).join("src"), &mut files);
    }
    let mut scanned = 0;
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        // Production code only: the tests name the verbs they prove refused.
        let production = text.split("#[cfg(test)]").next().unwrap();
        if !production.contains("\"systemctl\"") {
            continue;
        }
        scanned += 1;
        for verb in VERBS {
            assert!(!production.contains(&format!("\"{verb}\"")), "\"{verb}\" in {}", f.display());
        }
    }
    assert!(scanned >= 2, "the files that run systemctl were not found");
}

/// The control center never suspends: alpheus does not handle sleep (docs/decisions.md). No
/// production line of the center or of its backends spells `"suspend"` as an argument or `Suspend`
/// as a label.
#[test]
fn no_suspend_anywhere_in_the_center() {
    let mut files = Vec::new();
    rs_files(&alpheus_common::workspace::crate_dir("alpheus-center").join("src"), &mut files);
    rs_files(&alpheus_common::workspace::crate_dir("alpheus-common").join("src").join("backends"), &mut files);
    // The power actions and session commands the center runs moved to alpheus-ipc.
    rs_files(&alpheus_common::workspace::crate_dir("alpheus-ipc").join("src").join("backends"), &mut files);
    // The journal queries' test names the word in a unit filter it proves refused.
    files.retain(|f| !f.ends_with("diagnostics/tests/query.rs"));
    let mut scanned = 0;
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let production = text.split("#[cfg(test)]").next().unwrap();
        scanned += 1;
        for word in ["\"suspend\"", "\"Suspend\"", "PowerAction::Suspend", "Suspend,"] {
            assert!(!production.contains(word), "{word} in {}", f.display());
        }
    }
    assert!(scanned > 20, "the center's sources were not found");
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn the_source_never_talks_to_the_compositor_or_the_displays_directly() {
    // Every crate in the workspace: its src/ (not its tests).
    let mut files = Vec::new();
    for krate in alpheus_common::workspace::crate_dirs() {
        let src = krate.join("src");
        if src.is_dir() {
            rs_files(&src, &mut files);
        }
    }
    assert!(files.len() > 500, "the workspace's sources were not found ({})", files.len());
    for f in files {
        let t = std::fs::read_to_string(&f).unwrap().to_lowercase();
        for word in ["dpms", "hyprctl", "niri msg", "swaymsg", "mmsg"] {
            assert!(!t.contains(word), "\"{word}\" in {}", f.display());
        }
    }
}

/// The control center program's files: this package and the `alpheus` binary package (their
/// `main.rs` and its memory test), `src/` and `tests/` of both, with `crates/` as the root their
/// paths are read against. The binary's files were under the scan before the state and drawing
/// moved out of it.
fn program_files() -> (PathBuf, Vec<PathBuf>) {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let mut files = Vec::new();
    for krate in ["alpheus-center", "alpheus"] {
        rs_files(&crates.join(krate).join("src"), &mut files);
        rs_files(&crates.join(krate).join("tests"), &mut files);
    }
    (crates, files)
}

/// The health checks connect to the compositor's socket named by the environment: only the real
/// entry point (`run.rs`, two reads) hands them the process's own; every other file under `src/`
/// and `tests/` (the worker, the checks, every test) gets an injected one, so `cargo test` never
/// reaches the session it runs in.
#[test]
fn nothing_but_the_real_entry_point_reads_the_process_environment() {
    let (root, files) = program_files();
    assert!(files.len() >= 20, "{files:?}");
    let mut run_rs = 0;
    for f in files.into_iter().filter(|f| f.file_name().is_some_and(|n| n != "guardrails.rs")) {
        let t = std::fs::read_to_string(&f).unwrap();
        let n: usize = ["env::var_os", "env::var(", "env::vars"].iter().map(|call| t.matches(call).count()).sum();
        if f == root.join("alpheus-center/src/app/center/run/mod.rs") {
            run_rs = n;
        } else if f == root.join("alpheus-center/src/diagnostics/report/host.rs") {
            // The report's user and compositor names, read by `Backends::system`'s diagnostics
            // only (see the test below).
            assert_eq!(n, 2, "host.rs reads the environment for the report's facts and nothing else");
        } else {
            assert_eq!(n, 0, "an environment read in {}: the environment must be injected", f.display());
        }
    }
    assert_eq!(run_rs, 2, "run.rs reads the environment exactly twice (the mode file's runtime dir and the worker's)");
}

/// `Backends::system` hands the diagnostics the machine's own journal directories, hostname,
/// user and machine id (`/var/log/journal`, `/etc/machine-id`, `$USER`): a test that built it
/// would read the real ones. Only the real worker (`run.rs`'s `run`) builds it; every test uses
/// `Backends::system_isolated`, whose diagnostics look in a directory that does not exist and
/// know no names.
#[test]
fn only_the_real_worker_builds_the_system_backends() {
    let (root, files) = program_files();
    let mut found = Vec::new();
    // Where it is defined, and its own test, which builds it over a fake executor and reads nothing.
    let own = [root.join("alpheus-center/src/backends/set.rs"), root.join("alpheus-center/src/backends/tests/set.rs")];
    for f in files.into_iter().filter(|f| f.file_name().is_some_and(|n| n != "guardrails.rs") && !own.contains(f)) {
        let t = std::fs::read_to_string(&f).unwrap();
        // The text of a call, not of a doc comment that names it.
        for (n, line) in t.lines().enumerate() {
            if line.contains("Backends::system(") && !line.trim_start().starts_with("//") {
                found.push(format!("{}:{}", f.strip_prefix(&root).unwrap().display(), n + 1));
            }
        }
    }
    assert_eq!(found.len(), 1, "Backends::system( outside the real worker: {found:?}");
    assert!(found[0].starts_with("alpheus-center/src/app/center/run/mod.rs:"), "{found:?}");
    // And the isolated one never reads the machine.
    let b = Backends::system_isolated(
        Arc::new(FakeExecutor::new()),
        std::env::temp_dir().join(format!("alpheus-guardrails-{}-isolated", std::process::id())),
    );
    assert!(!b.diagnostics.journal_readable());
    let text = b.diagnostics.report("Mango", 3);
    assert!(!text.contains("kernel "), "no kernel release was read: {text}");
}

/// The control center starts a process of its own in two places only: `process_launcher.rs` (the
/// tool a tab hands the terminal to) and the binary's `main.rs` (the terminal when no daemon runs).
/// The tools it can start by default are the four known ones, whatever `[commands]` says later.
#[test]
fn the_control_center_starts_the_known_tools_only() {
    use alpheus_center::app::center::App;
    use alpheus_center::config::Config;
    use alpheus_center::input::keymap::Keymap;
    use alpheus_center::look::theme::Theme;
    use alpheus_center::state::intent::external::External;
    use std::time::Instant;

    const TOOLS: [&str; 4] = ["wiremix", "nmtui", "bluetui", "nmtui-edit"];
    let app = App::new(Config::default(), Theme::default(), Keymap::default(), Instant::now());
    for e in External::ALL {
        let argv = app.external_argv(e);
        assert!(TOOLS.contains(&argv.program()), "program off the list: {argv:?}");
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let mut files = Vec::new();
    for krate in ["alpheus-center", "alpheus"] {
        rs_files(&crates.join(krate).join("src"), &mut files);
    }
    let mut starters = Vec::new();
    for f in files.iter().filter(|f| f.file_name().is_some_and(|n| n != "tests.rs") && !f.components().any(|c| c.as_os_str() == "tests")) {
        let text = std::fs::read_to_string(f).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap();
        if ["Command::new", ".spawn(", ".spawn_argv(", ".exec("].iter().any(|w| code.contains(w)) {
            starters.push(f.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    starters.sort();
    assert_eq!(starters, ["main.rs", "process_launcher.rs"], "a process is started outside the two known places");
}
