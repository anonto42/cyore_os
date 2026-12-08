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

/// Clockwise turn that makes a viewfinder frame upright on the screen, and whether to mirror it.
/// libacdk's preview was made for the factory test, which put frames straight on the panel: the
/// 480x640 frames are upright for the panel's natural portrait position (both sensors; the front
/// preview turned 90 equals its photo, the back photo needs 90 clockwise, 2026-12-08). The shell is
/// drawn turned by the screen rotation `orientation` (fbmirror: at 90, panel (x, y) shows
/// (y, 799 - x)), so the frame is turned back by it. The front camera is mirrored like every
/// selfie viewfinder (its photo is not).
pub fn rotation(s: CameraSensor, orientation: u16) -> (u16, bool) {
    ((360 - orientation % 360) % 360, s == CameraSensor::Sub)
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
    /// Path of that photo as apps see it (opened by the thumbnail button).
    pub last_path: Option<String>,
    /// Small picture of the last photo (the viewfinder frame when the shutter was pressed).
    pub thumb: Option<Canvas>,
    /// The frame at the shutter press, kept until the photo is saved.
    pub shot_thumb: Option<Canvas>,
    /// Until then a first "off" or "error" line is the previous session's, not this one's (a switch
    /// ends the old helper, which writes "off").
    pub fresh_until: u64,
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
            last_path: None,
            thumb: None,
            shot_thumb: None,
            fresh_until: 0,
            next_keepalive: 0,
        }
    }
}

impl CameraModel {
    /// Keep a small copy of the current frame for the thumbnail (at most `side` px).
    pub fn grab_thumb(&mut self, side: u32) {
        self.shot_thumb = self.frame.as_ref().and_then(|f| {
            let (w, h) = (f.width().max(1) as u32, f.height().max(1) as u32);
            let k = side as f32 / w.max(h) as f32;
            f.scaled(
                ((w as f32 * k) as u32).max(1),
                ((h as f32 * k) as u32).max(1),
            )
        });
    }

    /// The shutter can be pressed: live and no photo on the way.
    pub fn can_shoot(&self) -> bool {
        self.state == CamState::Live && self.pending.is_none()
    }

    /// A new state line at `now`; false when nothing changed.
    pub fn on_state(&mut self, line: &str, now: u64) -> bool {
        let s = parse_state(line);
        if s == self.state {
            return false;
        }
        if now < self.fresh_until {
            if matches!(s, CamState::Off | CamState::Error(_)) {
                return false;
            }
            self.fresh_until = 0;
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
        let asked = self.pending.take().filter(|p| !p.is_empty());
        let thumb = self.shot_thumb.take();
        Some(match shot {
            Shot::Saved { path, .. } => {
                self.last = Some(name.clone());
                self.last_path = Some(asked.unwrap_or(path));
                if thumb.is_some() {
                    self.thumb = thumb;
                }
                (format!("Saved to Pictures: {name}"), ok)
            }
            Shot::Failed { why, .. } if why.is_empty() => ("Photo failed".into(), ok),
            Shot::Failed { why, .. } => (format!("Photo failed: {why}"), ok),
        })
    }
}
