//! `PowerProfiles`, the profiles through `powerprofilesctl` and the two toggles `[quick]` configures.

use crate::backends::energy::Energy;
use crate::backends::energy::profiles::Profiles;
use crate::backends::env::Env;
use crate::backends::error::{BackendError, unparsable};
use crate::backends::power::keep_awake::KeepAwake;
use crate::backends::result::{BResult, run_ok};
use crate::exec::executor::Executor;
use std::path::PathBuf;
use std::sync::Arc;

const TOOL: &str = "powerprofilesctl";

pub struct PowerProfiles {
    exec: Arc<dyn Executor>,
    keep_awake: Option<KeepAwake>,
    /// `[quick] night_light`, read and run as `keep_awake` is.
    night_light: Option<KeepAwake>,
    /// Where a `process:` state looks: `/proc`, unless a test points it elsewhere.
    proc_root: PathBuf,
    /// What a `state` path expands `$VAR` from: injected, never the process's own (only `run.rs` reads that).
    env: Env,
}

impl PowerProfiles {
    pub fn new(exec: Arc<dyn Executor>, keep_awake: Option<KeepAwake>, proc_root: PathBuf, env: Env) -> Self {
        PowerProfiles { exec, keep_awake, night_light: None, proc_root, env }
    }

    /// The same, with `[quick] night_light` (None when it has no `toggle`).
    pub fn with_night_light(mut self, night_light: Option<KeepAwake>) -> Self {
        self.night_light = night_light;
        self
    }

    /// A toggle's state, by `toggle_state`'s forms; not configured is `NotConfigured` naming it.
    fn state_of(&self, toggle: &Option<KeepAwake>, name: &str) -> BResult<Option<bool>> {
        let t = toggle.as_ref().ok_or_else(|| not_configured(name))?;
        Ok(crate::config::toggle_state::read(&t.state, &self.proc_root, &*self.env))
    }

    /// Runs a toggle's configured argv as given.
    fn press(&self, toggle: &Option<KeepAwake>, name: &str) -> BResult<()> {
        let argv = &toggle.as_ref().ok_or_else(|| not_configured(name))?.toggle;
        let (program, args) = argv.split_first().ok_or_else(|| not_configured(name))?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        run_ok(&*self.exec, program, &args).map(|_| ())
    }
}

fn not_configured(name: &str) -> BackendError {
    BackendError::NotConfigured(format!("{name} is not configured in bar.toml's [quick]"))
}

impl Energy for PowerProfiles {
    fn profiles(&self) -> BResult<Profiles> {
        parse_list(&run_ok(&*self.exec, TOOL, &["list"])?)
    }

    fn set_profile(&self, name: &str) -> BResult<()> {
        run_ok(&*self.exec, TOOL, &["set", name]).map(|_| ())
    }

    fn keep_awake(&self) -> BResult<Option<bool>> {
        self.state_of(&self.keep_awake, "Keep awake")
    }

    fn toggle_keep_awake(&self) -> BResult<()> {
        self.press(&self.keep_awake, "Keep awake")
    }

    fn night_light(&self) -> BResult<Option<bool>> {
        self.state_of(&self.night_light, "Night light")
    }

    fn toggle_night_light(&self) -> BResult<()> {
        self.press(&self.night_light, "Night light")
    }
}

/// Profile lines: `* name:` (active) or `  name:`; details are indented by 4.
pub fn parse_list(out: &str) -> BResult<Profiles> {
    let mut active = None;
    let mut available = Vec::new();
    for line in out.lines() {
        let (star, rest) = if let Some(r) = line.strip_prefix("* ") {
            (true, r)
        } else if let Some(r) = line.strip_prefix("  ") {
            (false, r)
        } else {
            continue;
        };
        if rest.starts_with(char::is_whitespace) {
            continue; // detail indented by 4 (CpuDriver…)
        }
        let Some(name) = rest.trim_end().strip_suffix(':') else { continue };
        if name.is_empty() || name.contains(char::is_whitespace) {
            continue;
        }
        if star {
            active = Some(name.to_string());
        }
        available.push(name.to_string());
    }
    match active {
        Some(active) => Ok(Profiles { active, available }),
        None => Err(unparsable(TOOL, "no active profile")),
    }
}
