//! Camera app session (owner request 2026-12-08). The camera itself is the fixed script
//! `/usr/local/sbin/cyore-camera stream <main|sub>`, run as a child in its own process group and
//! polled from the daemon loop (never waited on). It writes everything the shell needs into
//! /run/cyore/camera: `frame.ppm` (newest viewfinder frame), `state` (one line) and `shot` (result of
//! the last photo); this side only starts it, hands it commands through the `cmd` file and keeps it
//! alive by touching `alive` (the helper ends its session when that file is 30 s old, so a shell
//! that went away never leaves the camera on).
//!
//! One camera at a time, and never two helpers: libacdk crashed when a new session started beside
//! one that was still closing. Switching sensors therefore asks the running helper to stop, waits
//! until it (and the camacdk it ran, which can outlive the script) is gone, then starts the next.
use cyore_hw::Root;
use cyore_proto::CameraSensor;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

mod proc;
pub use proc::{exif_orientation, exit_reason};
use proc::{helper_pid, kill_child, kill_pid, touch, write_line};

pub const SCRIPT: &str = "/usr/local/sbin/cyore-camera";
pub const DIR: &str = "/run/cyore/camera";
pub const PICTURES: &str = "/root/Pictures";
const LOG: &str = "/var/log/cyore-camera-stream.log";
/// After `stop` the helper closes the session itself; past this it is killed.
const STOP_GRACE: Duration = Duration::from_secs(8);
const PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

#[derive(Debug, PartialEq, Eq)]
pub enum CameraError {
    /// `shoot` while no viewfinder is open.
    NotRunning,
    Failed(String),
}

struct Run {
    child: Child,
    sensor: CameraSensor,
    stop_by: Option<Instant>,
}

pub struct Camera {
    root: Root,
    script: PathBuf,
    dir: PathBuf,
    pictures: PathBuf,
    log: PathBuf,
    run: Option<Run>,
    /// Sensor to start once the previous helper is completely gone, and the deadline after which
    /// a camacdk still alive is killed.
    next: Option<(CameraSensor, Instant)>,
    stop_grace: Duration,
}

impl Camera {
    pub fn new(root: &Root) -> Self {
        Camera {
            root: root.clone(),
            script: root.p(SCRIPT),
            dir: root.p(DIR),
            pictures: root.p(PICTURES),
            log: root.p(LOG),
            run: None,
            next: None,
            stop_grace: STOP_GRACE,
        }
    }

    /// Shorter grace period for tests.
    pub fn set_stop_grace(&mut self, d: Duration) {
        self.stop_grace = d;
    }

    pub fn running(&self) -> Option<CameraSensor> {
        self.run
            .as_ref()
            .filter(|r| r.stop_by.is_none())
            .map(|r| r.sensor)
    }

    /// `camera {start}`: open the viewfinder of `sensor`, or keep the open one alive. A running
    /// session of the other sensor is stopped first and this one follows when it is gone.
    /// Answers "starting" or "live".
    pub fn start(
        &mut self,
        sensor: CameraSensor,
        now: Instant,
    ) -> Result<&'static str, CameraError> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| CameraError::Failed(format!("camera folder: {e}")))?;
        touch(&self.dir.join("alive"));
        if self.running() == Some(sensor) {
            return Ok("live");
        }
        let busy = self.run.is_some() || helper_pid(&self.root, &self.dir).is_some();
        if busy {
            self.stop(now);
            let by = self.next.map_or(now + self.stop_grace, |(_, t)| t);
            self.next = Some((sensor, by));
            write_line(
                &self.dir.join("state"),
                &format!("starting {}", sensor.as_str()),
            );
            return Ok("starting");
        }
        self.next = None;
        self.spawn(sensor)?;
        Ok("starting")
    }

    fn spawn(&mut self, sensor: CameraSensor) -> Result<(), CameraError> {
        write_line(
            &self.dir.join("state"),
            &format!("starting {}", sensor.as_str()),
        );
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
            .map_err(|e| CameraError::Failed(format!("camera log: {e}")))?;
        let err = log
            .try_clone()
            .map_err(|e| CameraError::Failed(format!("camera log: {e}")))?;
        let mut cmd = Command::new(&self.script);
        cmd.arg("stream")
            .arg(sensor.as_str())
            .env_clear()
            .env("PATH", PATH)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(err);
        if self.root.base() != Path::new("/") {
            cmd.env("CYORE_ROOT", self.root.base());
        }
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let child = cmd.spawn().map_err(|e| {
            let why = match e.kind() {
                std::io::ErrorKind::NotFound => "cyore-camera is not installed".to_string(),
                _ => format!("cannot run cyore-camera: {e}"),
            };
            write_line(&self.dir.join("state"), &format!("error {why}"));
            CameraError::Failed(why)
        })?;
        self.run = Some(Run {
            child,
            sensor,
            stop_by: None,
        });
        Ok(())
    }

    /// `camera {shoot}`: ask the helper for a photo; answers the path it will be saved to. The
    /// result arrives in `shot` ("ok <path> <bytes>" / "fail <path> <why>"). `orientation` is the
    /// screen rotation: the photo records the matching EXIF orientation.
    pub fn shoot(&mut self, orientation: u16) -> Result<String, CameraError> {
        let Some(sensor) = self.running() else {
            return Err(CameraError::NotRunning);
        };
        std::fs::create_dir_all(&self.pictures)
            .map_err(|e| CameraError::Failed(format!("Pictures folder: {e}")))?;
        let stamp = jiff::Zoned::now().strftime("%Y%m%d_%H%M%S").to_string();
        let mut name = format!("IMG_{stamp}.jpg");
        let mut n = 2;
        while self.pictures.join(&name).exists() && n < 100 {
            name = format!("IMG_{stamp}_{n}.jpg");
            n += 1;
        }
        let host = self.pictures.join(&name);
        touch(&self.dir.join("alive"));
        let o = exif_orientation(sensor, orientation);
        self.send(&format!("shoot {} {o}", host.display()))?;
        Ok(format!("{PICTURES}/{name}"))
    }

    /// `camera {stop}`: the helper closes the session; `tick` kills it if it does not.
    pub fn stop(&mut self, now: Instant) -> &'static str {
        self.next = None;
        let Some(r) = self.run.as_mut() else {
            return "off";
        };
        if r.stop_by.is_none() {
            r.stop_by = Some(now + self.stop_grace);
            let _ = self.send("stop");
        }
        "stopping"
    }

    /// Reap the helper and start a queued sensor; true when something changed (the shell reads
    /// the state file itself).
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut did = self.reap(now);
        if let Some((sensor, by)) = self.next {
            if self.run.is_none() {
                match helper_pid(&self.root, &self.dir) {
                    Some(_) if now < by => {}
                    Some(pid) => kill_pid(pid),
                    None => {
                        self.next = None;
                        if self.spawn(sensor).is_err() {
                            return true;
                        }
                        did = true;
                    }
                }
            }
        }
        did
    }

    fn reap(&mut self, now: Instant) -> bool {
        let Some(r) = self.run.as_mut() else {
            return false;
        };
        match r.child.try_wait() {
            Ok(None) => {
                if r.stop_by.is_some_and(|t| now >= t) {
                    if let Some(mut r) = self.run.take() {
                        kill_child(&mut r.child);
                    }
                    if let Some(pid) = helper_pid(&self.root, &self.dir) {
                        kill_pid(pid);
                    }
                    if self.next.is_none() {
                        write_line(&self.dir.join("state"), "off");
                    }
                    return true;
                }
                false
            }
            Ok(Some(st)) => {
                let stopping = r.stop_by.is_some();
                self.run = None;
                if self.next.is_some() {
                    // the next sensor's "starting" line stays: the switch is not an ending
                    return true;
                }
                let state = std::fs::read_to_string(self.dir.join("state")).unwrap_or_default();
                let settled = state.starts_with("off") || state.starts_with("error");
                if !settled {
                    let line = if st.success() || stopping {
                        "off".to_string()
                    } else {
                        format!("error {}", exit_reason(st.code()))
                    };
                    write_line(&self.dir.join("state"), &line);
                }
                true
            }
            Err(_) => {
                if let Some(mut r) = self.run.take() {
                    kill_child(&mut r.child);
                }
                true
            }
        }
    }

    fn send(&self, line: &str) -> Result<(), CameraError> {
        let tmp = self.dir.join("cmd.tmp");
        std::fs::write(&tmp, format!("{line}\n"))
            .and_then(|_| std::fs::rename(&tmp, self.dir.join("cmd")))
            .map_err(|e| CameraError::Failed(format!("camera command: {e}")))
    }
}

#[cfg(test)]
mod tests;
