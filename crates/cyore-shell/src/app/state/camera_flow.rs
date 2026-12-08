//! Camera screen state changes (owner request 2026-12-08): opening and leaving it, the keepalive,
//! taps, the background reader's events and the core's replies.
use crate::camera::{worker::Event, CamState, CameraTarget, KEEPALIVE_MS};
use cyore_proto::{CameraAction, CameraSensor};
use cyore_ui::components::{Tab, Tone};
use serde_json::Value;

use super::cmd::{Cmd, Outcome};
use super::App;

/// After the session ended on its own (idle, screen off) the next start waits at least this long.
const RESTART_MS: u64 = 2_000;
/// After a start, an "off"/"error" line this soon is the previous session's (see `fresh_until`).
const FRESH_MS: u64 = 3_000;
/// Thumbnail of the last photo, longest side in px.
const THUMB_PX: u32 = 144;

impl App {
    /// The Camera screen opened: start the viewfinder of the chosen sensor.
    pub(super) fn camera_enter(&mut self, out: &mut Outcome) {
        let c = &mut self.model.camera;
        c.state = CamState::Starting;
        c.frame = None;
        c.pending = None;
        c.next_keepalive = self.now + KEEPALIVE_MS;
        c.fresh_until = self.now + FRESH_MS;
        let s = c.sensor;
        if self.model.connected {
            out.cmd(Cmd::Camera(CameraAction::Start, Some(s)));
        }
    }

    /// The Camera screen closed: the camera goes off at once.
    pub(super) fn camera_leave(&mut self, out: &mut Outcome) {
        let c = &mut self.model.camera;
        c.state = CamState::Off;
        c.frame = None;
        c.pending = None;
        c.next_keepalive = 0;
        out.cmd(Cmd::Camera(CameraAction::Stop, None));
    }

    /// True while the screen wants the helper's files read (the shell loop drives the reader).
    pub fn camera_open(&self) -> bool {
        self.active == Tab::Camera
    }

    /// Keepalive (and restart after the session ended on its own); from `tick`.
    pub(super) fn camera_tick(&mut self, now: u64) {
        let c = &mut self.model.camera;
        if self.active != Tab::Camera || c.next_keepalive == 0 || now < c.next_keepalive {
            return;
        }
        c.next_keepalive = now + KEEPALIVE_MS;
        if !self.model.connected || matches!(c.state, CamState::Error(_)) {
            return;
        }
        if c.state == CamState::Off {
            c.state = CamState::Starting;
        }
        let s = c.sensor;
        self.queued.push(Cmd::Camera(CameraAction::Start, Some(s)));
    }

    pub(super) fn on_camera_tap(&mut self, t: CameraTarget, out: &mut Outcome) {
        let connected = self.model.connected;
        let c = &mut self.model.camera;
        match t {
            CameraTarget::Shutter if connected && c.can_shoot() => {
                // placeholder until the core answers the file name: no second shot meanwhile
                c.pending = Some(String::new());
                c.grab_thumb(THUMB_PX);
                out.cmd(Cmd::Camera(CameraAction::Shoot, None));
            }
            CameraTarget::Switch if connected => {
                c.sensor = match c.sensor {
                    CameraSensor::Main => CameraSensor::Sub,
                    CameraSensor::Sub => CameraSensor::Main,
                };
                self.camera_enter(out);
            }
            CameraTarget::Retry if connected => self.camera_enter(out),
            CameraTarget::Last => {
                let Some(path) = c.last_path.clone() else {
                    return;
                };
                match crate::media::player_for(crate::media::Kind::Image, &self.model.status) {
                    Some(app) if connected => {
                        out.cmd(Cmd::LaunchFile {
                            app: app.to_string(),
                            path: path.clone(),
                        });
                        out.cmd(Cmd::MediaRemember(path));
                    }
                    Some(_) => self.toast("Not connected to the system service", Tone::Warning),
                    None => self.toast(crate::media::Kind::Image.missing_hint(), Tone::Warning),
                }
            }
            _ => {}
        }
        out.dirty = true;
    }

    /// An event from the background reader; true when the screen needs a redraw.
    pub fn on_camera(&mut self, ev: Event) -> bool {
        if self.active != Tab::Camera {
            return false;
        }
        let c = &mut self.model.camera;
        match ev {
            Event::State(line) => {
                if !c.on_state(&line, self.now) {
                    return false;
                }
                if c.state == CamState::Off && c.next_keepalive > 0 {
                    // ended on its own (idle while the screen was off): start again shortly
                    c.next_keepalive = c.next_keepalive.min(self.now + RESTART_MS);
                }
                true
            }
            Event::Shot(line) => match c.on_shot(&line) {
                Some((msg, ok)) => {
                    self.toast(msg, if ok { Tone::Info } else { Tone::Danger });
                    true
                }
                None => false,
            },
            Event::Frame(cv) => {
                if !matches!(c.state, CamState::Live | CamState::Shooting) {
                    return false;
                }
                c.frame = Some(cv);
                true
            }
        }
    }

    /// The core's answer to a `camera` command.
    pub(super) fn on_camera_reply(&mut self, ok: bool, data: &Value, err: Option<String>) {
        let c = &mut self.model.camera;
        if ok {
            if let Some(p) = data["path"].as_str() {
                c.pending = Some(p.to_string());
            }
            return;
        }
        let msg = err.unwrap_or_else(|| "camera request failed".into());
        c.shot_thumb = None;
        if c.pending.take().is_some() {
            self.toast(format!("Photo failed: {msg}"), Tone::Danger);
        } else if self.active == Tab::Camera {
            c.state = CamState::Error(msg);
            c.frame = None;
        }
    }
}
