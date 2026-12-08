//! Camera screen state: what the helper's `state` and `shot` lines mean, and the newest frame.
use cyore_proto::CameraSensor;
use cyore_ui::Canvas;

/// The app repeats `camera {start}` this often while it is open: the core touches the helper's
/// `alive` file (the helper ends its session when nobody asked for 30 s).
pub const KEEPALIVE_MS: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CamState {
    Off,
    Starting,
    Live,
    Shooting,
    /// Why the camera could not be used (shown as "Camera unavailable").
    Error(String),
}

/// One `state` line from the helper or the core: "starting <s>", "live <s> <w>x<h>", "shooting",
/// "error <why>", "off".
pub fn parse_state(line: &str) -> CamState {
    let l = line.trim();
    let (word, rest) = l.split_once(' ').unwrap_or((l, ""));
    match word {
        "starting" => CamState::Starting,
        "live" => CamState::Live,
        "shooting" => CamState::Shooting,
        "error" => {
            let why = clean(rest);
            CamState::Error(if why.is_empty() {
                "the camera failed".into()
            } else {
                why
            })
        }
        _ => CamState::Off,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shot {
    Saved { path: String, bytes: u64 },
    Failed { path: String, why: String },
}

/// The helper's `shot` line: "ok <path> <bytes>" or "fail <path> <why>".
pub fn parse_shot(line: &str) -> Option<Shot> {
    let mut it = line.trim().splitn(3, ' ');
    let (word, path, rest) = (it.next()?, it.next()?, it.next().unwrap_or(""));
    match word {
        "ok" => Some(Shot::Saved {
            path: path.into(),
            bytes: rest.trim().parse().ok()?,
        }),
        "fail" => Some(Shot::Failed {
            path: path.into(),
            why: clean(rest),
        }),
        _ => None,
    }
}

/// Printable, bounded text from a file another process wrote.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Clockwise turn that makes a viewfinder frame upright, and whether to mirror it. The sensors
/// deliver 480x640 portrait buffers; the front (sub) one turned 90 degrees matches its photos
/// (checked on the tablet 2026-12-08) and is mirrored like every selfie viewfinder. The back (main)
/// one is mounted the other way round (not yet checked with the lens uncovered).
pub fn rotation(s: CameraSensor) -> (u16, bool) {
    match s {
        CameraSensor::Main => (270, false),
        CameraSensor::Sub => (90, true),
    }
}

pub struct CameraModel {
    pub sensor: CameraSensor,
    pub state: CamState,
    /// Newest viewfinder frame, already upright.
    pub frame: Option<Canvas>,
    /// Path the core answered for the photo being taken.
    pub pending: Option<String>,
    /// File name of the last photo saved in this session.
    pub last: Option<String>,
    /// When to repeat `camera {start}` (0 = not open).
    pub next_keepalive: u64,
}

impl Default for CameraModel {
    fn default() -> Self {
        CameraModel {
            sensor: CameraSensor::Main,
            state: CamState::Off,
            frame: None,
            pending: None,
            last: None,
            next_keepalive: 0,
        }
    }
}

impl CameraModel {
    /// The shutter can be pressed: live and no photo on the way.
    pub fn can_shoot(&self) -> bool {
        self.state == CamState::Live && self.pending.is_none()
    }

    /// A new state line; false when nothing changed.
    pub fn on_state(&mut self, line: &str) -> bool {
        let s = parse_state(line);
        if s == self.state {
            return false;
        }
        if matches!(s, CamState::Off | CamState::Error(_)) {
            self.frame = None;
            self.pending = None;
        }
        self.state = s;
        true
    }

    /// A finished photo; Some(toast text, success) when it is the one this app asked for.
    pub fn on_shot(&mut self, line: &str) -> Option<(String, bool)> {
        let shot = parse_shot(line)?;
        let (path, ok) = match &shot {
            Shot::Saved { path, .. } => (path.as_str(), true),
            Shot::Failed { path, .. } => (path.as_str(), false),
        };
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        let mine = self
            .pending
            .as_deref()
            .is_some_and(|p| p.rsplit('/').next() == Some(name.as_str()));
        if !mine {
            return None;
        }
        self.pending = None;
        Some(match shot {
            Shot::Saved { .. } => {
                self.last = Some(name.clone());
                (format!("Saved {name}"), ok)
            }
            Shot::Failed { why, .. } if why.is_empty() => ("Photo failed".into(), ok),
            Shot::Failed { why, .. } => (format!("Photo failed: {why}"), ok),
        })
    }
}
