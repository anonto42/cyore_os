//! CPU profile: Active/Idle/Off (owner request 2026-11-26, docs/plans/52 parts B and F). Pure:
//! takes activity/screen/sleep events and a loadavg reading, decides the profile; a separate pure
//! function turns a profile into the actual cpu/policy state (`domain/logic/cpu/apply.rs`).
use super::Ms;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profile {
    /// All cores online, no frequency cap.
    Active,
    /// Screen on, no input for a while: the little cluster plus the boot cpu, capped.
    Idle,
    /// Screen off or asleep: the boot cpu only, powersave.
    Off,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Cfg {
    /// Screen on, no touch/key for this long -> Idle.
    pub idle_after_s: u32,
    /// The little cluster's cap while Idle.
    pub idle_max_khz: u32,
    /// Idle reverts to Active when the 1-minute load average rises above this (a task is busy
    /// even though nothing has been touched, e.g. video playback with no hardware decode path).
    /// Default 14.0 because MTK MT6765 kernel has 11 kernel threads permanently in uninterruptible
    /// sleep (D state), establishing a baseline idle load average of ~11.2 - 11.5.
    pub idle_loadavg_max: f64,
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            idle_after_s: 3,
            idle_max_khz: 1_200_000,
            idle_loadavg_max: 14.0,
        }
    }
}

#[derive(Debug)]
pub struct Cpu {
    cfg: Cfg,
    profile: Profile,
    last_activity: Ms,
}

impl Cpu {
    /// Always starts Active: a crash must never leave the CPU capped past the next core start.
    pub fn new(cfg: Cfg, now: Ms) -> Self {
        Cpu {
            cfg,
            profile: Profile::Active,
            last_activity: now,
        }
    }

    pub fn set_cfg(&mut self, cfg: Cfg) {
        self.cfg = cfg;
    }

    pub fn profile(&self) -> Profile {
        self.profile
    }

    pub fn idle_max_khz(&self) -> u32 {
        self.cfg.idle_max_khz
    }

    /// A touch, key or gesture happened: always back to Active. Returns true if the profile
    /// changed (the caller re-applies the hardware state only then).
    pub fn on_activity(&mut self, now: Ms) -> bool {
        self.last_activity = now;
        self.set(Profile::Active)
    }

    /// The screen turned on or off (dim still counts as on for CPU purposes). Waking counts as
    /// activity, so it does not go straight back to Idle on the very next tick.
    pub fn on_screen(&mut self, screen_on: bool, now: Ms) -> bool {
        if !screen_on {
            return self.set(Profile::Off);
        }
        self.last_activity = now;
        self.set(Profile::Active)
    }

    /// Entering or leaving Sleep. Mirrors `on_screen`: Sleep forces Off, waking from it is
    /// activity.
    pub fn on_sleep(&mut self, asleep: bool, now: Ms) -> bool {
        self.on_screen(!asleep, now)
    }

    /// Call on every tick while the screen is on and the device is not asleep (the caller already
    /// knows those two from its own state; `on_screen`/`on_sleep` own the Off transition so this
    /// never needs to re-decide it). `loadavg` is `None` when unreadable: never treated as busy,
    /// consistent with "never guessed" for unavailable hardware reads.
    pub fn tick(&mut self, now: Ms, loadavg: Option<f64>) -> bool {
        if self.profile == Profile::Off {
            return false;
        }
        if loadavg.is_some_and(|l| l > self.cfg.idle_loadavg_max) {
            return self.on_activity(now);
        }
        let idle_ms = now.saturating_sub(self.last_activity);
        if self.profile == Profile::Active && idle_ms >= self.cfg.idle_after_s as u64 * 1000 {
            return self.set(Profile::Idle);
        }
        false
    }

    fn set(&mut self, p: Profile) -> bool {
        if self.profile == p {
            return false;
        }
        self.profile = p;
        true
    }
}

/// What the hardware should look like for a profile, given the real cpufreq policy layout. Never
/// guessed: an empty `policies` (no cpufreq support, or a test root) yields nothing to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desired {
    pub online: Vec<u32>,
    pub offline: Vec<u32>,
    /// The little cluster's policy name and the frequency to cap it to, only set for Idle.
    pub cap: Option<(String, u32)>,
    /// Policy names to push back to their own hardware maximum (every policy, except the one in
    /// `cap`).
    pub uncap: Vec<String>,
    pub governor: &'static str,
}

/// The little cluster is whichever policy has the lowest `max_khz` (ties: the first by name).
/// `None` when no policy reports a `max_khz` at all (nothing to compare, never guessed).
fn little_cluster(policies: &[cyore_hw::sysfs::CpuPolicy]) -> Option<&str> {
    let mut sorted: Vec<&cyore_hw::sysfs::CpuPolicy> = policies.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    sorted
        .iter()
        .filter(|p| p.max_khz.is_some())
        .min_by_key(|p| p.max_khz)
        .map(|p| p.name.as_str())
}

pub fn desired(
    profile: Profile,
    policies: &[cyore_hw::sysfs::CpuPolicy],
    idle_max_khz: u32,
) -> Desired {
    let little = little_cluster(policies);
    let mut online = Vec::new();
    let mut offline = Vec::new();
    let mut cap = None;
    let mut uncap = Vec::new();
    for p in policies {
        let is_little = little == Some(p.name.as_str());
        for &cpu in &p.cpus {
            let want_online = cpu == 0
                || match profile {
                    Profile::Active => true,
                    Profile::Idle => is_little,
                    Profile::Off => false,
                };
            if want_online {
                online.push(cpu);
            } else {
                offline.push(cpu);
            }
        }
        if profile == Profile::Idle && is_little {
            cap = Some((p.name.clone(), idle_max_khz));
        } else {
            uncap.push(p.name.clone());
        }
    }
    online.sort_unstable();
    offline.sort_unstable();
    Desired {
        online,
        offline,
        cap,
        uncap,
        governor: if profile == Profile::Off {
            "powersave"
        } else {
            "schedutil"
        },
    }
}

#[cfg(test)]
mod tests;
