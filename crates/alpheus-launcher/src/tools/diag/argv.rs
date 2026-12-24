//! The command lines of the diagnostics.

use crate::tools::diag::scan::Scan;

/// The target and the ports of a "Specific ports" answer: the first word, then the rest. None when
/// the ports are missing.
pub fn split_ports(text: &str) -> Option<(&str, &str)> {
    let (target, ports) = text.trim().split_once(char::is_whitespace)?;
    let ports = ports.trim();
    (!ports.is_empty()).then_some((target, ports))
}

/// Whether `ports` is only digits, commas and dashes (`22,80,8000-8100`). The text becomes the value
/// of `-p`, so anything else (`-oN /tmp/x`, `--script=x`, a space) could pass nmap an option. nmap's
/// `T:`/`U:` prefixes are left out on purpose: the box takes plain port lists.
pub fn valid_ports(ports: &str) -> bool {
    !ports.is_empty() && ports.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '-')
}

/// The argv of `scan`: None when something it needs is missing (the target, the ports, or the subnet
/// of a sweep). A target comes after `--`.
pub fn scan_argv(scan: Scan, target: Option<&str>, ports: Option<&str>, subnet: Option<&str>) -> Option<Vec<String>> {
    let nmap = |sudo: bool, flags: &[&str], target: &str| -> Vec<String> {
        let front: &[&str] = if sudo { &["sudo", "nmap"] } else { &["nmap"] };
        front.iter().chain(flags).chain(&["--", target]).map(|s| s.to_string()).collect()
    };
    if scan == Scan::HostDiscovery {
        return Some(vec!["nmap".to_string(), "-sn".to_string(), subnet?.to_string()]);
    }
    let target = target.map(str::trim).filter(|t| !t.is_empty())?;
    Some(match scan {
        Scan::HostDiscovery => return None,
        Scan::Quick => nmap(false, &["-F"], target),
        Scan::Full => nmap(false, &["-p-"], target),
        Scan::Services => nmap(false, &["-sV"], target),
        Scan::Scripts => nmap(false, &["-sC", "-sV"], target),
        Scan::Ports => nmap(false, &["-p", ports.filter(|p| !p.trim().is_empty())?], target),
        Scan::Udp => nmap(true, &["-sU", "--top-ports", "20"], target),
        Scan::Vuln => nmap(false, &["--script", "vuln"], target),
        Scan::Os => nmap(true, &["-O"], target),
        Scan::Aggressive => nmap(true, &["-A"], target),
    })
}

/// The argv of the USB events built-in (`sh -c`, because two streams share one terminal; the
/// script is fixed, nothing typed goes in it). The trap stops `udevadm` with the terminal. It differs
/// from the plain `trap "kill 0" EXIT INT TERM` on purpose: `kill 0` signals the whole
/// group, itself included, so the TERM re-ran the trap without end and bash crashed on every close;
/// the trap is cleared first.
pub fn usb_events_argv() -> Vec<String> {
    [
        "sh",
        "-c",
        "trap 'trap - EXIT INT TERM; kill 0' EXIT INT TERM; udevadm monitor --udev --subsystem-match=usb & journalctl -kf -n 30 --grep=usb",
    ]
    .map(String::from)
    .to_vec()
}
