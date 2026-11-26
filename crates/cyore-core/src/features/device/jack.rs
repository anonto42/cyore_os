//! Headphone jack route / mic source (owner request 2026-11-12, change `headphone-mic-jack`).
//! The core owns the persisted override (`/var/lib/cyore/jack-force`: `none|headphones|headset`)
//! and applies it (plus any future live detection, see `cyore_hw::jack` and
//! `crate::logic::jack`) by running the fixed script `/usr/local/sbin/cyore-audio jack <route>
//! <mic>`, as a child with a timeout, polled from the daemon loop (never waited on) — the same
//! pattern as `volume.rs` and `hotspot.rs`.
use crate::logic::jack::{self as logic, MicSource, Route};
use cyore_hw::Root;
use cyore_proto::{JackKind, JackStatus};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub const SCRIPT: &str = "/usr/local/sbin/cyore-audio";
pub const FILE: &str = "/var/lib/cyore/jack-force";
const PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const TIMEOUT: Duration = Duration::from_secs(15);
/// Live accdet detection is re-read this often (`mt6357-accdet.ko` is loaded at boot when
/// present, so this is a real read, not the no-op it once was).
const DETECT_EVERY: Duration = Duration::from_secs(2);
/// A real plug/unplug motion and the switch's own mechanical bounce can make the two detection
/// paths below (the immediate switch event and this periodic poll, both reading the same
/// underlying hardware) disagree several times in a row before settling (owner report
/// 2026-11-27: unplugging did not switch back to the speaker automatically). A reading must hold
/// steady for this long before it is actually applied.
const DEBOUNCE: Duration = Duration::from_millis(300);

fn parse_kind(s: &str) -> Option<JackKind> {
    match s.trim() {
        "headphones" => Some(JackKind::Headphones),
        "headset" => Some(JackKind::HeadsetWithMic),
        _ => None,
    }
}

fn kind_name(k: JackKind) -> &'static str {
    match k {
        JackKind::Headphones => "headphones",
        JackKind::HeadsetWithMic => "headset",
    }
}

struct Run {
    child: Child,
    deadline: Instant,
}

pub struct Jack {
    root: Root,
    script: PathBuf,
    file: PathBuf,
    base: Option<PathBuf>,
    st: JackStatus,
    run: Option<Run>,
    pending: bool,
    next_detect: Instant,
    timeout: Duration,
    /// Most recently observed raw reading from either detection path, not yet committed to
    /// `st.detected` until it has held for `DEBOUNCE`.
    candidate: Option<JackKind>,
    candidate_since: Instant,
}

impl Jack {
    pub fn new(root: &Root, now: Instant) -> Self {
        let file = root.p(FILE);
        let forced = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| parse_kind(&t));
        let mut j = Jack {
            root: root.clone(),
            script: root.p(SCRIPT),
            file,
            base: (root.base() != std::path::Path::new("/")).then(|| root.base().to_path_buf()),
            st: JackStatus {
                detected: None,
                forced,
                route: None,
            },
            run: None,
            pending: false,
            next_detect: now,
            timeout: TIMEOUT,
            candidate: None,
            candidate_since: now,
        };
        j.recompute();
        // apply once at startup so a core restart re-asserts the saved route
        j.pending = true;
        j
    }

    /// Test hook: how long the script may run.
    pub fn set_timeout(&mut self, d: Duration) {
        self.timeout = d;
    }

    pub fn status(&self) -> JackStatus {
        self.st
    }

    /// Live headset event from hardware switch (SW_HEADPHONE_INSERT). Debounced: see `observe`.
    pub fn on_headset_event(&mut self, plugged: bool, now: Instant) -> bool {
        let raw = if plugged {
            Some(JackKind::Headphones)
        } else {
            None
        };
        self.observe(raw, now)
    }

    /// Record a raw reading from either detection path. Does not commit it to `st.detected` by
    /// itself -- `tick` does that once the reading has held for `DEBOUNCE`, so a mechanical bounce
    /// across a real plug/unplug motion does not apply (and re-apply, and re-apply...) a route
    /// that never actually settles there.
    fn observe(&mut self, raw: Option<JackKind>, now: Instant) -> bool {
        if raw != self.candidate {
            self.candidate = raw;
            self.candidate_since = now;
            true
        } else {
            false
        }
    }

    fn recompute(&mut self) {
        self.st.route = logic::effective(self.st.detected, self.st.forced);
    }

    /// `jack_force {route}`: owner Settings override. `None` clears it.
    pub fn set_force(&mut self, route: Option<JackKind>) -> JackStatus {
        if route != self.st.forced {
            self.st.forced = route;
            self.recompute();
            self.save();
            self.pending = true;
        }
        self.st
    }

    fn save(&self) {
        let text = match self.st.forced {
            Some(k) => kind_name(k).to_string(),
            None => "none".to_string(),
        };
        if let Some(d) = self.file.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut tmp = self.file.as_os_str().to_owned();
        tmp.push(".tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
    }

    fn spawn(&mut self, now: Instant) {
        let route = match logic::route_for(self.st.route) {
            Route::Headphone => "headphone",
            Route::Speaker => "speaker",
        };
        let mic = match logic::mic_source_for(self.st.route) {
            MicSource::HeadsetMic => "headset",
            MicSource::BuiltIn => "builtin",
        };
        let mut cmd = Command::new(&self.script);
        cmd.args(["jack", route, mic])
            .env_clear()
            .env("PATH", PATH)
            .env("HOME", "/root")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(b) = &self.base {
            cmd.env("CYORE_AUDIO_ROOT", b);
        }
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        if let Ok(child) = cmd.spawn() {
            self.run = Some(Run {
                child,
                deadline: now + self.timeout,
            });
        }
    }

    fn kill(mut r: Run) {
        if let Some(pid) = rustix::process::Pid::from_raw(r.child.id() as i32) {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
        let _ = r.child.kill();
        let _ = r.child.wait();
    }

    /// Poll the child, re-read live detection, commit a candidate once it has settled, start the
    /// next job. True on a change.
    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.st;
        if now >= self.next_detect {
            self.next_detect = now + DETECT_EVERY;
            let detected = match cyore_hw::jack::read_jack_state(&self.root) {
                Some(cyore_hw::jack::JackState::Empty) | None => None,
                Some(cyore_hw::jack::JackState::Headphones) => Some(JackKind::Headphones),
                Some(cyore_hw::jack::JackState::HeadsetWithMic) => Some(JackKind::HeadsetWithMic),
            };
            self.observe(detected, now);
        }
        if self.candidate != self.st.detected
            && now.saturating_duration_since(self.candidate_since) >= DEBOUNCE
        {
            eprintln!(
                "cyore-core: jack detected {:?} -> {:?}",
                self.st.detected, self.candidate
            );
            self.st.detected = self.candidate;
            self.recompute();
            self.pending = true;
        }
        if let Some(r) = self.run.as_mut() {
            match r.child.try_wait() {
                Ok(Some(_)) => {
                    self.run = None;
                }
                Ok(None) if now >= r.deadline => {
                    eprintln!("cyore-core: cyore-audio timed out");
                    if let Some(r) = self.run.take() {
                        Self::kill(r);
                    }
                }
                Ok(None) => {}
                Err(_) => self.run = None,
            }
        }
        if self.run.is_none() && self.pending {
            self.pending = false;
            self.spawn(now);
        }
        self.st != before
    }
}

#[cfg(test)]
mod tests;
