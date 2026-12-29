//! `HostFacts`, what the bug report and its redactions know of this machine and this user.

use super::redact::{MIN_NAME, Redactions};
use crate::text::clean_line;

/// What the report and its redactions need to know about this machine and this user.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostFacts {
    pub kernel: String,
    pub os: String,
    pub users: Vec<String>,
    pub homes: Vec<String>,
    pub host: Option<String>,
    pub machine_id: Option<String>,
}

/// The `release` field of a `uname(2)` answer: never the node name next to it.
pub fn release_of(u: &libc::utsname) -> String {
    // SAFETY: `release` is a NUL-terminated array the kernel filled.
    let c = unsafe { std::ffi::CStr::from_ptr(u.release.as_ptr()) };
    clean_line(&c.to_string_lossy(), 64)
}

/// `PRETTY_NAME` of an os-release file's text (quotes removed).
pub fn os_pretty(os_release: &str) -> String {
    os_release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| clean_line(v.trim().trim_matches('"').trim_matches('\''), 80))
        .unwrap_or_default()
}

/// The real name (the first comma-separated field of GECOS) and each word of it of
/// `MIN_NAME` characters or more.
pub(super) fn real_name_words(gecos: &str) -> Vec<String> {
    let name = gecos.split(',').next().unwrap_or("").trim();
    let mut out = Vec::new();
    if !name.is_empty() {
        out.push(name.to_string());
        out.extend(name.split_whitespace().filter(|w| w.chars().count() >= MIN_NAME).map(str::to_string));
    }
    out
}

impl HostFacts {
    /// Reads them: `uname`, `/etc/os-release`, `$USER`, `$HOME`, the passwd entry, the host name and
    /// the machine id. Small files, read once per report.
    pub fn gather() -> HostFacts {
        // SAFETY: uname fills the zeroed struct owned here.
        let kernel = unsafe {
            let mut u: libc::utsname = std::mem::zeroed();
            if libc::uname(&mut u) == 0 { release_of(&u) } else { String::new() }
        };
        let read = |p: &str| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let (mut users, mut homes) = (Vec::new(), Vec::new());
        for var in ["USER", "LOGNAME"] {
            users.extend(std::env::var(var).ok());
        }
        homes.extend(std::env::var("HOME").ok());
        // SAFETY: getpwuid_r writes into the buffers owned here; the strings are copied at once.
        // A buffer too small answers ERANGE: retried bigger, up to 64 KiB.
        unsafe {
            let mut size = 2048;
            while size <= 65536 {
                let mut pwd: libc::passwd = std::mem::zeroed();
                let mut buf = vec![0 as libc::c_char; size];
                let mut found: *mut libc::passwd = std::ptr::null_mut();
                let rc = libc::getpwuid_r(crate::paths::euid(), &mut pwd, buf.as_mut_ptr(), buf.len(), &mut found);
                if rc == libc::ERANGE {
                    size *= 2;
                    continue;
                }
                if rc == 0 && !found.is_null() {
                    users.push(std::ffi::CStr::from_ptr(pwd.pw_name).to_string_lossy().into_owned());
                    homes.push(std::ffi::CStr::from_ptr(pwd.pw_dir).to_string_lossy().into_owned());
                    // The real name (the first comma-separated field of GECOS), when there is one.
                    if !pwd.pw_gecos.is_null() {
                        let gecos = std::ffi::CStr::from_ptr(pwd.pw_gecos).to_string_lossy().into_owned();
                        users.extend(real_name_words(&gecos));
                    }
                }
                break;
            }
        }
        HostFacts {
            kernel,
            os: read("/etc/os-release").map(|s| os_pretty(&s)).unwrap_or_default(),
            users,
            homes,
            host: read("/proc/sys/kernel/hostname"),
            machine_id: read("/etc/machine-id"),
        }
    }

    /// A host name that is one of the words of the distribution's own name (`nixos` on NixOS, the
    /// installer's default) is no secret, and replacing it would shred `NixOS 25.05` and the store
    /// paths: it is left out. So is the first label of a qualified one (`nixos.lan`), which would
    /// shred the same words; the whole name is still replaced. Without an os name, `nixos` and
    /// `localhost` stand in.
    pub fn redactions(&self) -> Redactions {
        let words: Vec<&str> = self.os.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let common = |label: &str| {
            let label = label.trim();
            if words.is_empty() {
                ["nixos", "localhost"].iter().any(|w| w.eq_ignore_ascii_case(label))
            } else {
                words.iter().any(|w| w.eq_ignore_ascii_case(label))
            }
        };
        let host = self.host.as_deref().filter(|h| !common(h));
        let short = host.is_none_or(|h| h.split_once('.').is_none_or(|(first, _)| !common(first)));
        Redactions::build(&self.users, &self.homes, host, short, self.machine_id.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::HostFacts;

    #[test]
    fn gather_reads_at_least_the_kernel_release() {
        // `uname` always answers. A boolean only: the facts are private.
        assert!(!HostFacts::gather().kernel.is_empty(), "no kernel release");
    }
}
