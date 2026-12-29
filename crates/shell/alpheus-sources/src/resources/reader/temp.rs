//! Temperature files: the hwmon and thermal-zone sensors a CPU or a GPU is read from, picked by name.

use super::*;

/// hwmon drivers of a CPU, by preference: Intel's package, AMD's Tdie/Tctl…
pub(super) const HWMON: [&str; 4] = ["coretemp", "k10temp", "zenpower", "cpu_thermal"];

/// Thermal zones of a CPU, by preference.
pub(super) const ZONES: [&str; 5] = ["x86_pkg_temp", "TCPU", "cpu-thermal", "cpu_thermal", "acpitz"];

/// hwmon drivers of a GPU, by preference.
pub(super) const GPU_HWMON: [&str; 5] = ["amdgpu", "nouveau", "i915", "xe", "nvidia"];

pub(super) fn first_line(path: &Path) -> Option<String> {
    let mut line = String::new();
    BufReader::new(File::open(path).ok()?).read_line(&mut line).ok()?;
    Some(line.trim().to_string())
}

/// A sysfs temperature (millidegrees) in °C, rounded.
pub fn read_temperature(path: &Path) -> Option<i16> {
    let milli: i64 = first_line(path)?.parse().ok()?;
    i16::try_from((milli as f64 / 1000.0).round() as i64).ok()
}

pub(super) fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Within one hwmon directory, the file to read: the input labelled `Tdie`
/// when present (AMD, modern `k10temp`), else the one labelled `Tctl` (AMD,
/// `temp1_input` without a `Tdie`: offset and hotter than the die), else
/// `temp1_input` (Intel's `coretemp` package, and every driver with no
/// Tdie/Tctl distinction).
pub(super) fn hwmon_temp(dir: &Path) -> PathBuf {
    let labelled = |label: &str| {
        entries(dir).into_iter().find_map(|p| {
            let stem = p.file_name()?.to_str()?.strip_suffix("_label")?.to_string();
            (first_line(&p)? == label).then(|| dir.join(format!("{stem}_input")))
        })
    };
    labelled("Tdie").or_else(|| labelled("Tctl")).unwrap_or_else(|| dir.join("temp1_input"))
}

/// Every hwmon directory with a temperature file: its driver name and that file.
pub(super) fn hwmon_list(root: &Path) -> Vec<(String, PathBuf)> {
    entries(&root.join("sys/class/hwmon"))
        .into_iter()
        .filter_map(|d| Some((first_line(&d.join("name"))?, hwmon_temp(&d))))
        .filter(|(_, p)| p.exists())
        .collect()
}

/// Every hwmon temperature file of the GPU named `hint`, or, empty, of the first driver of
/// `GPU_HWMON` found. Never a thermal zone (none names a GPU reliably); several matches when
/// several cards share a driver, the caller takes the max.
pub fn pick_gpu(root: &Path, hint: &str) -> Vec<PathBuf> {
    let hwmon = hwmon_list(root);
    let find_all = |name: &str| -> Vec<PathBuf> { hwmon.iter().filter(|(n, _)| n == name).map(|(_, p)| p.clone()).collect() };
    if !hint.is_empty() {
        return find_all(hint);
    }
    GPU_HWMON.iter().map(|n| find_all(n)).find(|v| !v.is_empty()).unwrap_or_default()
}

/// Every hwmon or thermal-zone file matching `hint` (or, empty, the first
/// name found by preference) — several when more than one package or driver
/// shares that name; the caller takes the max.
pub fn pick_sensor(root: &Path, hint: &str) -> Vec<PathBuf> {
    let hwmon = hwmon_list(root);
    let zones: Vec<(String, PathBuf)> = entries(&root.join("sys/class/thermal"))
        .into_iter()
        .filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("thermal_zone")))
        .filter_map(|d| Some((first_line(&d.join("type"))?, d.join("temp"))))
        .collect();
    let find_all = |list: &[(String, PathBuf)], name: &str| -> Vec<PathBuf> {
        list.iter().filter(|(n, _)| n == name).map(|(_, p)| p.clone()).collect()
    };
    if !hint.is_empty() {
        let hw = find_all(&hwmon, hint);
        return if !hw.is_empty() { hw } else { find_all(&zones, hint) };
    }
    for n in HWMON {
        let hw = find_all(&hwmon, n);
        if !hw.is_empty() {
            return hw;
        }
    }
    for n in ZONES {
        let z = find_all(&zones, n);
        if !z.is_empty() {
            return z;
        }
    }
    Vec::new()
}
