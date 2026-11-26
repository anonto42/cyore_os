use crate::Root;
use std::io::Write;

pub const BACKLIGHT: &str = "/sys/class/leds/lcd-backlight/brightness";
/// cpufreq sysfs directory (all policy clusters share the same prefix on MT6765).
const CPUFREQ_BASE: &str = "/sys/devices/system/cpu/cpufreq";

/// Read a sysfs/proc file, trimmed. None if missing or unreadable.
pub fn read_trim(root: &Root, path: &str) -> Option<String> {
    std::fs::read_to_string(root.p(path))
        .ok()
        .map(|s| s.trim().to_string())
}

pub fn read_backlight(root: &Root) -> Option<u32> {
    read_trim(root, BACKLIGHT)?.parse().ok()
}

/// Write the backlight (clamped to 0-255).
pub fn write_backlight(root: &Root, value: u32) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(root.p(BACKLIGHT))?;
    f.write_all(value.min(255).to_string().as_bytes())
}

/// Write `governor` (e.g. `"powersave"` / `"schedutil"`) to every cpufreq policy on the SoC.
/// Best-effort: missing or read-only paths are silently skipped (no kernel governor support, test
/// root, or read-only mount).  Returns the number of policies updated (0 is not an error).
pub fn write_cpufreq_governor(root: &Root, governor: &str) -> usize {
    let base = root.p(CPUFREQ_BASE);
    let Ok(rd) = std::fs::read_dir(&base) else {
        return 0;
    };
    let mut count = 0usize;
    for entry in rd.flatten() {
        if !entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with("policy"))
        {
            continue;
        }
        let path = entry.path().join("scaling_governor");
        if std::fs::write(&path, governor).is_ok() {
            count += 1;
        }
    }
    count
}

/// Uptime in seconds from /proc/uptime.
pub fn uptime_s(root: &Root) -> Option<f64> {
    read_trim(root, "/proc/uptime")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The 1-minute load average from /proc/loadavg (first field).
pub fn loadavg_1m(root: &Root) -> Option<f64> {
    read_trim(root, "/proc/loadavg")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// One cpufreq policy cluster (MT6765: policy0 = cpu0-3, policy4 = cpu4-7; never assume which is
/// "big"/"little" by name, compare `max_khz`).
pub struct CpuPolicy {
    pub name: String,
    pub cpus: Vec<u32>,
    pub max_khz: Option<u32>,
}

/// Every cpufreq policy the kernel exposes. Empty if cpufreq is unavailable (test root, no
/// cpufreq support): callers must treat that as "nothing to do", never guess a layout.
pub fn cpu_policies(root: &Root) -> Vec<CpuPolicy> {
    let base = root.p(CPUFREQ_BASE);
    let Ok(rd) = std::fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !name.starts_with("policy") {
            continue;
        }
        let dir = entry.path();
        let cpus = std::fs::read_to_string(dir.join("related_cpus"))
            .ok()
            .map(|s| {
                s.split_whitespace()
                    .filter_map(|t| t.parse().ok())
                    .collect()
            })
            .unwrap_or_default();
        let max_khz = std::fs::read_to_string(dir.join("cpuinfo_max_freq"))
            .ok()
            .and_then(|s| s.trim().parse().ok());
        out.push(CpuPolicy {
            name,
            cpus,
            max_khz,
        });
    }
    out
}

/// None if the cpu has no hotplug `online` file at all (true of the boot CPU on many kernels: it
/// cannot be offlined, so the file does not exist; never guessed as "online" from its absence by a
/// caller that needs to know for certain -- see `write_cpu_online`, which refuses cpu 0 outright).
pub fn read_cpu_online(root: &Root, cpu: u32) -> Option<bool> {
    let p = read_trim(root, &format!("/sys/devices/system/cpu/cpu{cpu}/online"))?;
    match p.as_str() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// Take a core online or offline. Refuses cpu 0 (the boot CPU) unconditionally, even if asked:
/// this is the one hard rule the domain logic must never be the only thing enforcing.
pub fn write_cpu_online(root: &Root, cpu: u32, on: bool) -> std::io::Result<()> {
    if cpu == 0 {
        return Err(std::io::Error::other("refusing to offline cpu0"));
    }
    std::fs::write(
        root.p(&format!("/sys/devices/system/cpu/cpu{cpu}/online")),
        if on { "1" } else { "0" },
    )
}

/// Cap (or, with the policy's own `max_khz`, uncap) one policy's maximum frequency.
pub fn write_policy_max_khz(root: &Root, policy: &str, khz: u32) -> std::io::Result<()> {
    std::fs::write(
        root.p(&format!("{CPUFREQ_BASE}/{policy}/scaling_max_freq")),
        khz.to_string(),
    )
}

pub fn read_policy_max_khz(root: &Root, policy: &str) -> Option<u32> {
    read_trim(root, &format!("{CPUFREQ_BASE}/{policy}/scaling_max_freq"))?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests;
