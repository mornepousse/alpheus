//! `SystemdTools`, the diagnostics read through systemd's own tools, each read bounded.

use crate::backends::diagnostics::Diagnostics;
use crate::backends::diagnostics::check_result::CheckResult;
use crate::backends::diagnostics::journal_read::JournalRead;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::backends::error::{BackendError, unparsable};
use crate::backends::result::{BResult, exec_error};
use crate::config::center::check::Check;
use crate::diagnostics::analyze::{self, Blame};
use crate::diagnostics::crashes::{self, Crash};
use crate::diagnostics::env;
use crate::diagnostics::journal;
use crate::diagnostics::names::valid_unit;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::query::{JournalQuery, journal_args};
use crate::diagnostics::report::crash::ReportCrash;
use crate::diagnostics::report::error::ReportError;
use crate::diagnostics::report::host::HostFacts;
use crate::diagnostics::report::restart_loop::ReportLoop;
use crate::diagnostics::report::unit::ReportUnit;
use crate::diagnostics::report::{self, ReportInputs};
use crate::diagnostics::show::{self, Restarts};
use crate::diagnostics::units::{self, FailedUnit};
use crate::exec::captured::end::CaptureEnd;
use crate::exec::captured::limits::CaptureLimits;
use crate::exec::error::ExecError;
use crate::exec::executor::{Executor, MAX_INPUT};
use crate::text::clean_line;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// 3 s, 256 KiB, 2,000 lines: the overview's reads.
pub(in crate::backends) const SMALL: CaptureLimits =
    CaptureLimits { deadline: Duration::from_secs(3), max_bytes: 256 << 10, max_lines: 2000 };

/// 3 s, 512 KiB, 20,000 lines: `show` of every service.
const SHOW: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(3), max_bytes: 512 << 10, max_lines: 20_000 };

/// 5 s, 256 KiB, 2,000 lines: the boot report.
const BOOT: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(5), max_bytes: 256 << 10, max_lines: 2000 };

/// The journal's first read: 5 s, 4 MiB (lines come from the query).
const JOURNAL_DEADLINE: Duration = Duration::from_secs(5);

const JOURNAL_BYTES: usize = 4 << 20;

/// A follow read: 2 s, 1 MiB, 1,000 entries.
const FOLLOW: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(2), max_bytes: 1 << 20, max_lines: 1001 };

const FOLLOW_ENTRIES: usize = 1000;

/// Most service units a picker lists per manager.
const MAX_SERVICES: usize = 512;

/// Most characters of a check's detail.
const CHECK_DETAIL: usize = 120;

pub struct SystemdTools {
    exec: Arc<dyn Executor>,
    /// Where the journal's per-machine directories are.
    journal_dirs: Vec<PathBuf>,
    /// What the report says of this machine; read when a report is made unless fixed here.
    facts: Option<HostFacts>,
}

impl SystemdTools {
    pub fn new(exec: Arc<dyn Executor>) -> Self {
        SystemdTools { exec, journal_dirs: vec![PathBuf::from("/var/log/journal"), PathBuf::from("/run/log/journal")], facts: None }
    }

    /// Tools that read nothing of the machine they run on: the journal under `journal_dirs`, the
    /// names and ids of `facts` (tests).
    #[cfg(any(test, feature = "testing"))]
    pub fn for_tests(exec: Arc<dyn Executor>, journal_dirs: Vec<PathBuf>, facts: HostFacts) -> Self {
        SystemdTools { exec, journal_dirs, facts: Some(facts) }
    }

    /// The same, with the machine's facts given (tests).
    pub fn with_facts(mut self, facts: HostFacts) -> Self {
        self.facts = Some(facts);
        self
    }

    /// The same, looking for the journal in `dirs` (tests).
    #[cfg(test)]
    pub fn with_journal_dirs(mut self, dirs: Vec<PathBuf>) -> Self {
        self.journal_dirs = dirs;
        self
    }

    /// The standard output of a command that ended by itself with code 0 (and, when
    /// `none_is_exit_1`, also with code 1 and nothing printed: `coredumpctl` with no crash). A
    /// deadline or a cap passed gives an error: half a JSON document is no answer.
    fn read(&self, prog: &str, args: &[&str], limits: CaptureLimits, none_is_exit_1: bool) -> BResult<Vec<u8>> {
        let got = self.exec.capture(prog, args, limits).map_err(|e| exec_error(prog, e))?;
        match got.end {
            CaptureEnd::Exited(Some(0)) => Ok(got.stdout),
            CaptureEnd::Exited(Some(1)) if none_is_exit_1 && got.stdout.is_empty() => Ok(Vec::new()),
            CaptureEnd::Exited(code) => Err(BackendError::Failed { tool: prog.to_string(), code, stderr: String::new() }),
            CaptureEnd::TimedOut => Err(BackendError::Timeout { tool: prog.to_string() }),
            CaptureEnd::Capped => Err(unparsable(prog, "output too large")),
        }
    }

    fn systemctl(&self, scope: Scope, args: &[&str], limits: CaptureLimits) -> BResult<Vec<u8>> {
        let mut all: Vec<&str> = Vec::new();
        if scope == Scope::User {
            all.push("--user");
        }
        all.extend_from_slice(args);
        self.read("systemctl", &all, limits, false)
    }
}

impl Diagnostics for SystemdTools {
    fn failed(&self, scope: Scope) -> BResult<Vec<FailedUnit>> {
        let out = self.systemctl(scope, &["list-units", "--failed", "--output=json", "--no-pager"], SMALL)?;
        units::parse_failed(&out).map_err(|e| unparsable("systemctl", e))
    }

    fn restarts(&self, scope: Scope, threshold: u32) -> BResult<Vec<Restarts>> {
        let out = self.systemctl(scope, &["show", "--property=Id,NRestarts,ActiveState,SubState", "--no-pager", "*.service"], SHOW)?;
        Ok(show::parse_restarts(&out, threshold))
    }

    fn service_units(&self, scope: Scope) -> BResult<Vec<String>> {
        let out = self.systemctl(scope, &["list-units", "--type=service", "--all", "--output=json", "--no-pager"], SHOW)?;
        let mut names: Vec<String> = units::parse_units(&out, usize::MAX)
            .map_err(|e| unparsable("systemctl", e))?
            .into_iter()
            .filter(|u| u.load == "loaded")
            .map(|u| u.unit)
            .collect();
        names.sort();
        names.truncate(MAX_SERVICES);
        Ok(names)
    }

    fn crashes(&self) -> BResult<Vec<Crash>> {
        let args = ["list", "--json=short", "--no-pager", "--reverse", "--since=-7d", "-n", "20"];
        let out = self.read("coredumpctl", &args, SMALL, true)?;
        if out.is_empty() {
            return Ok(Vec::new());
        }
        crashes::parse_crashes(&out).map_err(|e| unparsable("coredumpctl", e))
    }

    fn boot_time(&self) -> BResult<String> {
        let out = self.read("systemd-analyze", &["time", "--no-pager"], SMALL, false)?;
        let text = String::from_utf8_lossy(&out);
        match text.lines().map(|l| clean_line(l, 200)).find(|l| !l.trim().is_empty()) {
            Some(line) => Ok(line),
            None => Err(unparsable("systemd-analyze", "no output")),
        }
    }

    fn blame(&self, max: usize) -> BResult<Vec<Blame>> {
        let out = self.read("systemd-analyze", &["blame", "--no-pager"], BOOT, false)?;
        Ok(analyze::parse_blame(&String::from_utf8_lossy(&out), max))
    }

    fn critical_chain(&self, max_lines: usize) -> BResult<Vec<String>> {
        let out = self.read("systemd-analyze", &["critical-chain", "--no-pager"], BOOT, false)?;
        Ok(String::from_utf8_lossy(&out).lines().map(|l| clean_line(l, 200)).filter(|l| !l.trim().is_empty()).take(max_lines).collect())
    }

    fn session_env(&self, names: &[&str]) -> BResult<Vec<(String, String)>> {
        let out = self.systemctl(Scope::User, &["show-environment"], SMALL)?;
        Ok(env::session_vars(&String::from_utf8_lossy(&out), names))
    }

    fn systemd_version(&self) -> BResult<String> {
        let out = self.read("systemctl", &["--version"], SMALL, false)?;
        match String::from_utf8_lossy(&out).lines().map(|l| clean_line(l, 100)).find(|l| !l.is_empty()) {
            Some(line) => Ok(line),
            None => Err(unparsable("systemctl", "no output")),
        }
    }

    fn journal(&self, query: &JournalQuery) -> BResult<JournalRead> {
        let args = journal_args(query).map_err(|e| unparsable("journalctl", e))?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (limits, max) = if query.after_cursor.is_some() {
            (FOLLOW, FOLLOW_ENTRIES)
        } else {
            let lines = query.lines.clamp(1, 5000) as usize;
            (CaptureLimits { deadline: JOURNAL_DEADLINE, max_bytes: JOURNAL_BYTES, max_lines: lines + 1 }, lines)
        };
        let got = self.exec.capture("journalctl", &refs, limits).map_err(|e| exec_error("journalctl", e))?;
        // A grep with no match, or a follow with nothing new, ends with code 1 and nothing printed.
        if let CaptureEnd::Exited(code) = got.end
            && code != Some(0)
            && !(code == Some(1) && got.stdout.is_empty())
        {
            return Err(BackendError::Failed { tool: "journalctl".into(), code, stderr: String::new() });
        }
        let (entries, more) = journal::parse_entries(&got.stdout, max);
        Ok(JournalRead { entries, capped: more || got.end == CaptureEnd::Capped, timed_out: got.end == CaptureEnd::TimedOut })
    }

    fn user_action(&self, action: UnitAction, unit: &str) -> BResult<()> {
        if !valid_unit(unit) {
            return Err(unparsable("systemctl", "not a unit name"));
        }
        let args: &[&str] = match action {
            UnitAction::Restart => &["--user", "--no-block", "restart", "--", unit],
            UnitAction::ResetFailed => &["--user", "reset-failed", "--", unit],
        };
        crate::backends::result::run_ok(&*self.exec, "systemctl", args).map(|_| ())
    }

    fn copy(&self, argv: &[String], text: &str) -> BResult<()> {
        let Some((prog, args)) = argv.split_first() else {
            return Err(BackendError::Failed { tool: "copy".into(), code: None, stderr: "no copy program configured".into() });
        };
        if text.len() > MAX_INPUT {
            return Err(BackendError::Failed { tool: prog.clone(), code: None, stderr: "the text is too large to copy".into() });
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.exec.spawn_with_input(prog, &args, &[text.as_bytes()]).map_err(|e| exec_error(prog, e))
    }

    fn journal_readable(&self) -> bool {
        system_journal_opens(&self.journal_dirs)
    }

    fn report(&self, compositor: &str, restart_loop: u32) -> String {
        let facts = self.facts.clone().unwrap_or_else(HostFacts::gather);
        let scope_name = |s: Scope| if s == Scope::User { "user" } else { "system" };
        let tag = |s: Scope, r: BResult<Vec<FailedUnit>>| r.map(|v| v.into_iter().map(|u| (s, u)).collect::<Vec<_>>());
        let failed = both(tag(Scope::System, self.failed(Scope::System)), tag(Scope::User, self.failed(Scope::User)));
        let loops_of = |s: Scope| self.restarts(s, restart_loop).map(|v| v.into_iter().map(|r| (s, r)).collect::<Vec<_>>());
        let loops = both(loops_of(Scope::System), loops_of(Scope::User));
        let crashes = self.crashes().ok();
        let errors = self.journal(&JournalQuery::report_errors(200)).ok();
        let systemd = self.systemd_version().ok().map(|l| l.strip_prefix("systemd ").unwrap_or(&l).to_string()).unwrap_or_default();
        let now = crate::local_time::unix_secs();
        let inputs = ReportInputs {
            when: report::utc::utc_stamp(now),
            alpheus: env!("CARGO_PKG_VERSION").to_string(),
            systemd,
            kernel: facts.kernel.clone(),
            compositor: clean_line(compositor, 20),
            os: facts.os.clone(),
            failed: failed.map(|v| {
                v.into_iter().map(|(s, u)| ReportUnit { unit: u.unit, scope: scope_name(s), description: u.description }).collect()
            }),
            loops: loops
                .map(|v| v.into_iter().map(|(s, r)| ReportLoop { unit: r.unit, scope: scope_name(s), restarts: r.restarts }).collect()),
            crashes: crashes.map(|v| {
                v.into_iter()
                    .map(|c| ReportCrash {
                        time: report::utc::utc_month_day(c.time_us / 1_000_000),
                        exe: c.exe_name,
                        signal: crashes::signal_name(c.signal).to_string(),
                    })
                    .collect()
            }),
            errors: errors.map(|r| {
                r.entries
                    .into_iter()
                    .map(|e| ReportError { time: report::utc::utc_clock(e.time_us / 1_000_000), ident: e.ident, message: e.message })
                    .collect()
            }),
        };
        report::build(&inputs, &facts.redactions())
    }

    fn check(&self, check: &Check) -> CheckResult {
        let Some((prog, args)) = check.run.split_first() else {
            return CheckResult { ok: false, detail: "no command".into() };
        };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.exec.run(prog, &args) {
            Ok(out) if out.success() => CheckResult { ok: true, detail: String::new() },
            Ok(out) => {
                let first = |s: &str| s.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| clean_line(l, CHECK_DETAIL));
                CheckResult { ok: false, detail: first(&out.stdout).or_else(|| first(&out.stderr)).unwrap_or_default() }
            }
            Err(ExecError::NotFound) => CheckResult { ok: false, detail: clean_line(&format!("{prog} not found"), CHECK_DETAIL) },
            Err(ExecError::Timeout) => CheckResult { ok: false, detail: clean_line(&format!("{prog} is not responding"), CHECK_DETAIL) },
            Err(ExecError::Io(e)) => CheckResult { ok: false, detail: clean_line(&e, CHECK_DETAIL) },
        }
    }
}

/// True when `system.journal` opens in one of the machine directories under `dirs`. Listing the
/// top directory proves nothing (it is world-readable); the file is what needs the group.
fn system_journal_opens(dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|dir| {
        let Ok(machines) = std::fs::read_dir(dir) else { return false };
        machines.flatten().take(8).any(|m| std::fs::File::open(m.path().join("system.journal")).is_ok())
    })
}

/// Both managers' lists, or None: half a list would read as a clean bill in the report.
fn both<T>(a: BResult<Vec<T>>, b: BResult<Vec<T>>) -> Option<Vec<T>> {
    match (a, b) {
        (Ok(mut a), Ok(b)) => {
            a.extend(b);
            Some(a)
        }
        _ => None,
    }
}
