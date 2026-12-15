//! The Tools menu's argv guardrail: what every built-in spawns is the configured command, a tab, or
//! one of the pinned diagnostics lines. Separate from `guardrails.rs`, which sits at its ceiling.

use std::path::PathBuf;

/// Removes a directory when it goes out of scope, even through a panic.
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Every built-in's argv is the configured command, `[actions] open_tab` with the tab, or the
/// terminal running `alpheus --tab <tab>`, nothing else, never through a shell. The diagnostics are
/// the only ones that name a program of their own, each in the one form pinned below: the fixed USB
/// events script and the default USB reset (the only two `sh -c`, both in the held terminal), the
/// control center with `--preset` (bare: it opens its own surface), and the ten nmap lines, each target behind `--`.
#[test]
fn every_builtin_argv_stays_on_the_allowlist() {
    use alpheus_daemon::config::QuickConfig;
    use alpheus_daemon::features::launcher::tools::app::{Commands, builtin_argv};
    use alpheus_daemon::features::launcher::tools::catalog::{BUILTINS, BuiltinAction};
    use alpheus_daemon::features::launcher::tools::config::BuiltinCommands;
    use alpheus_daemon::features::launcher::tools::diag::Subnet;
    struct Net;
    impl Subnet for Net {
        fn default_v4(&self) -> Option<String> {
            Some("192.168.1.0/24".to_string())
        }
    }
    use std::os::unix::fs::PermissionsExt;
    let bin = std::env::temp_dir().join(format!("alpheus-guardrails-{}-builtins", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    let _bin_guard = RemoveOnDrop(bin.clone());
    let programs = ["loginctl", "keepawake", "nightlight", "my-ctl", "foot", "alpheus"];
    for p in programs {
        std::fs::write(bin.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let dirs = [bin.clone()];
    let mut quick = QuickConfig::default();
    quick.keep_awake.toggle = vec!["keepawake".into(), "--flip".into()];
    quick.night_light.toggle = vec!["nightlight".into()];
    let reload = vec!["my-ctl".to_string(), "reload-bar".to_string()];
    // A set `open_tab` is run as given (empty, a tab asks the managed window and spawns nothing).
    let open_tab = vec!["alpheus".to_string(), "--tab".to_string(), "{tab}".to_string()];
    let hold = vec!["foot".to_string(), "--hold".to_string(), "-e".to_string()];
    let usb_reset = BuiltinCommands::default().usb_reset;
    let c = Commands {
        quick: &quick,
        reload: &reload,
        open_tab: &open_tab,
        terminal_hold: &hold,
        usb_reset: &usb_reset,
        subnet: &Net,
        choice: None,
        text: None,
        path_dirs: &dirs,
    };
    let strings = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    // The nmap lines, one per scan label; the `choice` and `text` are the box's answers.
    let held = |rest: &[&str]| strings(&["foot", "--hold", "-e"]).into_iter().chain(strings(rest)).collect::<Vec<String>>();
    let scans: [(&str, Option<&str>, Vec<String>); 10] = [
        ("Host discovery (ping sweep)", None, held(&["nmap", "-sn", "192.168.1.0/24"])),
        ("Quick scan (common ports)", Some("t"), held(&["nmap", "-F", "--", "t"])),
        ("Full scan (all ports)", Some("t"), held(&["nmap", "-p-", "--", "t"])),
        ("Services and versions", Some("t"), held(&["nmap", "-sV", "--", "t"])),
        ("Default scripts and versions", Some("t"), held(&["nmap", "-sC", "-sV", "--", "t"])),
        ("Specific ports", Some("t 22,80"), held(&["nmap", "-p", "22,80", "--", "t"])),
        ("UDP scan (top 20, sudo)", Some("t"), held(&["sudo", "nmap", "-sU", "--top-ports", "20", "--", "t"])),
        ("Vulnerabilities (--script vuln)", Some("t"), held(&["nmap", "--script", "vuln", "--", "t"])),
        ("OS detection (sudo)", Some("t"), held(&["sudo", "nmap", "-O", "--", "t"])),
        ("Aggressive scan -A (sudo)", Some("t"), held(&["sudo", "nmap", "-A", "--", "t"])),
    ];
    let scan = BUILTINS.iter().find(|b| b.id == "diag.scan").expect("the scan built-in");
    for (label, text, expected) in scans {
        let c = Commands { choice: Some(label), text, ..c };
        assert_eq!(builtin_argv(scan, &c), Ok(Some(expected)), "{label}");
    }
    let mut spawned = 0;
    for b in &BUILTINS {
        if b.action == BuiltinAction::Scan {
            continue;
        }
        let got = builtin_argv(b, &c).unwrap_or_else(|e| panic!("{}: {e}", b.id));
        let expected: Option<Vec<String>> = match b.action {
            BuiltinAction::Lock => Some(quick.lock.clone()),
            BuiltinAction::Toggle(t) => Some(t.config(&quick).toggle.clone()),
            BuiltinAction::Reload => Some(reload.clone()),
            BuiltinAction::Tab => {
                let slug = b.id.strip_prefix("tab.").expect("a tab id");
                Some(["alpheus", "--tab", slug].map(String::from).to_vec())
            }
            BuiltinAction::UsbEvents => Some(held(&[
                "sh",
                "-c",
                "trap 'trap - EXIT INT TERM; kill 0' EXIT INT TERM; udevadm monitor --udev --subsystem-match=usb & journalctl -kf -n 30 --grep=usb",
            ])),
            BuiltinAction::UsbReset => Some(held(&["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"])),
            // The one program of its own besides the diagnostics: the QR card beside the daemon, no argument.
            BuiltinAction::WifiQr => {
                Some(vec![std::env::current_exe().unwrap().with_file_name("alpheus-wifi-qr").to_string_lossy().into_owned()])
            }
            _ => None,
        };
        assert_eq!(got, expected, "{}", b.id);
        if let Some(argv) = got {
            // The two pinned scripts above are the only shell lines.
            let shell = matches!(b.action, BuiltinAction::UsbEvents | BuiltinAction::UsbReset);
            assert!(shell || !argv.iter().any(|a| a == "sh" || a == "-c"), "{}: {argv:?}", b.id);
            spawned += 1;
        }
    }
    assert!(spawned >= 5, "the spawning built-ins were reached: {spawned}");
}
