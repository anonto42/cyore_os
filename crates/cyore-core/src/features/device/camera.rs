//! Camera app session (owner request 2026-12-08). The camera itself is the fixed script
//! `/usr/local/sbin/cyore-camera stream <main|sub>`, run as a child in its own process group and
//! polled from the daemon loop (never waited on). It writes everything the shell needs into
//! /run/cyore/camera: `frame.ppm` (newest viewfinder frame), `state` (one line) and `shot` (result of
//! the last photo); this side only starts it, hands it commands through the `cmd` file and keeps it
//! alive by touching `alive` (the helper ends its session when that file is 30 s old, so a shell
//! that went away never leaves the camera on).
use cyore_hw::Root;
use cyore_proto::CameraSensor;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub const SCRIPT: &str = "/usr/local/sbin/cyore-camera";
pub const DIR: &str = "/run/cyore/camera";
pub const PICTURES: &str = "/root/Pictures";
const LOG: &str = "/var/log/cyore-camera-stream.log";
/// After `stop` the helper closes the session itself; past this the process group is killed.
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

    /// `camera {start}`: open the viewfinder of `sensor`, or keep the open one alive. Another
    /// sensor's session is ended first (one camera at a time). Answers "starting" or "live".
    pub fn start(&mut self, sensor: CameraSensor) -> Result<&'static str, CameraError> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| CameraError::Failed(format!("camera folder: {e}")))?;
        touch(&self.dir.join("alive"));
        if self.running() == Some(sensor) {
            return Ok("live");
        }
        if let Some(r) = self.run.take() {
            kill(r);
        }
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
        Ok("starting")
    }

    /// `camera {shoot}`: ask the helper for a photo; answers the path it will be saved to. The
    /// result arrives in `shot` ("ok <path> <bytes>" / "fail <path> <why>").
    pub fn shoot(&mut self) -> Result<String, CameraError> {
        if self.running().is_none() {
            return Err(CameraError::NotRunning);
        }
        std::fs::create_dir_all(&self.pictures)
            .map_err(|e| CameraError::Failed(format!("Pictures folder: {e}")))?;
        let stamp = jiff::Zoned::now().strftime("%Y%m%d_%H%M%S").to_string();
        let mut name = format!("IMG_{stamp}.jpg");
        let mut n = 2;
        while self.pictures.join(&name).exists() && n < 100 {
            name = format!("IMG_{stamp}_{n}.jpg");
            n += 1;
        }
        let virt = format!("{PICTURES}/{name}");
        let host = self.pictures.join(&name);
        touch(&self.dir.join("alive"));
        self.send(&format!("shoot {}", host.display()))?;
        Ok(virt)
    }

    /// `camera {stop}`: the helper closes the session; `tick` kills it if it does not.
    pub fn stop(&mut self, now: Instant) -> &'static str {
        let Some(r) = self.run.as_mut() else {
            return "off";
        };
        if r.stop_by.is_none() {
            r.stop_by = Some(now + self.stop_grace);
            let _ = self.send("stop");
        }
        "stopping"
    }

    /// Reap the helper; true when it ended (the shell reads the state file itself).
    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(r) = self.run.as_mut() else {
            return false;
        };
        match r.child.try_wait() {
            Ok(None) => {
                if r.stop_by.is_some_and(|t| now >= t) {
                    if let Some(r) = self.run.take() {
                        kill(r);
                    }
                    write_line(&self.dir.join("state"), "off");
                    return true;
                }
                false
            }
            Ok(Some(st)) => {
                let stopping = r.stop_by.is_some();
                self.run = None;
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
                if let Some(r) = self.run.take() {
                    kill(r);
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

/// Why `cyore-camera stream` ended, in words for the app (its exit codes, see the script).
pub fn exit_reason(code: Option<i32>) -> String {
    match code {
        Some(3) => "the camera is busy (another camera session runs)".into(),
        Some(124) => "the camera stopped answering".into(),
        Some(98) => "the camera sandbox could not be set up".into(),
        Some(c) => format!("the camera helper failed (exit {c})"),
        None => "the camera helper was killed".into(),
    }
}

fn kill(mut r: Run) {
    if let Some(pid) = rustix::process::Pid::from_raw(r.child.id() as i32) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    let _ = r.child.kill();
    let _ = r.child.wait();
}

fn touch(p: &Path) {
    let _ = std::fs::write(p, b"");
}

/// One state line, replaced by rename so the shell never reads half of it.
fn write_line(p: &Path, line: &str) {
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, format!("{line}\n")).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

#[cfg(test)]
mod tests;
