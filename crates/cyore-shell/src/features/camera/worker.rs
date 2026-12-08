//! Reads the camera helper's files on a background thread while the Camera screen is open: the
//! newest frame (binary PPM, decoded, turned upright and mirrored here so the UI thread only scales
//! it), the `state` line and the `shot` line. Each file is read again only when its inode, size or
//! modification time changed (the helper replaces them by rename). Closed screen = an idle thread.
use super::model::rotation;
use cyore_hw::Root;
use cyore_proto::CameraSensor;
use cyore_ui::{Canvas, Color};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

pub const DIR: &str = "/run/cyore/camera";
/// Frames larger than this are refused (the helper writes 480x640).
const MAX_SIDE: usize = 2048;
const POLL: Duration = Duration::from_millis(80);
const IDLE: Duration = Duration::from_millis(250);

pub enum Event {
    State(String),
    Shot(String),
    Frame(Canvas),
}

struct Ctl {
    on: AtomicBool,
    /// 0 = main, 1 = sub.
    sensor: AtomicU8,
    /// Screen rotation (0/90/180/270).
    orientation: AtomicU16,
}

pub struct Worker {
    ctl: Arc<Ctl>,
    rx: Receiver<Event>,
}

impl Worker {
    pub fn start(root: Root) -> Worker {
        let ctl = Arc::new(Ctl {
            on: AtomicBool::new(false),
            sensor: AtomicU8::new(0),
            orientation: AtomicU16::new(0),
        });
        let (tx, rx) = channel();
        let c2 = ctl.clone();
        std::thread::spawn(move || run(root.p(DIR), c2, tx));
        Worker { ctl, rx }
    }

    /// Watch the files (Camera screen open) or stop; `sensor` and the screen rotation
    /// `orientation` set how frames are turned.
    pub fn set(&self, on: bool, sensor: CameraSensor, orientation: u16) {
        self.ctl.orientation.store(orientation, Ordering::SeqCst);
        let s = match sensor {
            CameraSensor::Main => 0,
            CameraSensor::Sub => 1,
        };
        self.ctl.sensor.store(s, Ordering::SeqCst);
        self.ctl.on.store(on, Ordering::SeqCst);
    }

    pub fn active(&self) -> bool {
        self.ctl.on.load(Ordering::SeqCst)
    }

    pub fn poll(&self) -> Vec<Event> {
        self.rx.try_iter().collect()
    }
}

type Stamp = Option<(u64, u64, i64, i64)>;

fn stamp(p: &Path) -> Stamp {
    let m = std::fs::metadata(p).ok()?;
    Some((m.ino(), m.size(), m.mtime(), m.mtime_nsec()))
}

fn run(dir: PathBuf, ctl: Arc<Ctl>, tx: Sender<Event>) {
    let (state_p, shot_p, frame_p) = (dir.join("state"), dir.join("shot"), dir.join("frame.ppm"));
    let (mut st, mut sh, mut fr): (Stamp, Stamp, Stamp) = (None, None, None);
    let mut was_on = false;
    loop {
        if !ctl.on.load(Ordering::SeqCst) {
            was_on = false;
            std::thread::sleep(IDLE);
            continue;
        }
        if !was_on {
            // a fresh look: the state and frame are new to the screen, an old shot line is not
            (st, fr, sh) = (None, None, stamp(&shot_p));
            was_on = true;
        }
        let s = stamp(&state_p);
        if s != st {
            st = s;
            let line = std::fs::read_to_string(&state_p).unwrap_or_else(|_| "off".into());
            if tx.send(Event::State(line)).is_err() {
                return;
            }
        }
        let s = stamp(&shot_p);
        if s != sh {
            sh = s;
            let line = std::fs::read_to_string(&shot_p).unwrap_or_default();
            if !line.trim().is_empty() && tx.send(Event::Shot(line)).is_err() {
                return;
            }
        }
        let s = stamp(&frame_p);
        if s.is_some() && s != fr {
            fr = s;
            let sensor = match ctl.sensor.load(Ordering::SeqCst) {
                1 => CameraSensor::Sub,
                _ => CameraSensor::Main,
            };
            let (deg, mirror) = rotation(sensor, ctl.orientation.load(Ordering::SeqCst));
            let frame = std::fs::read(&frame_p)
                .ok()
                .and_then(|b| decode_ppm(&b, deg, mirror));
            if let Some(cv) = frame {
                if tx.send(Event::Frame(cv)).is_err() {
                    return;
                }
            }
        }
        std::thread::sleep(POLL);
    }
}

/// A binary PPM ("P6 w h 255", 8-bit RGB) as a canvas turned `deg` clockwise (0/90/180/270) and
/// optionally mirrored left-right. None for anything else or a short file.
pub fn decode_ppm(b: &[u8], deg: u16, mirror: bool) -> Option<Canvas> {
    let mut pos = 0;
    let mut field = || -> Option<&[u8]> {
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let start = pos;
        while pos < b.len() && !b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        (pos > start).then(|| &b[start..pos])
    };
    if field()? != b"P6" {
        return None;
    }
    let num = |f: &[u8]| std::str::from_utf8(f).ok()?.parse::<usize>().ok();
    let (sw, sh, max) = (num(field()?)?, num(field()?)?, num(field()?)?);
    if sw == 0 || sh == 0 || sw > MAX_SIDE || sh > MAX_SIDE || max != 255 {
        return None;
    }
    let data = b.get(pos + 1..pos + 1 + sw * sh * 3)?;
    let turned = deg == 90 || deg == 270;
    let (dw, dh) = if turned { (sh, sw) } else { (sw, sh) };
    let mut cv = Canvas::new(dw as u32, dh as u32, Color { r: 0, g: 0, b: 0 })?;
    let out = cv.rgba_mut();
    for dy in 0..dh {
        for dx0 in 0..dw {
            let dx = if mirror { dw - 1 - dx0 } else { dx0 };
            let (x, y) = match deg {
                90 => (dy, sh - 1 - dx),
                180 => (sw - 1 - dx, sh - 1 - dy),
                270 => (sw - 1 - dy, dx),
                _ => (dx, dy),
            };
            let i = (y * sw + x) * 3;
            let o = (dy * dw + dx0) * 4;
            out[o..o + 4].copy_from_slice(&[data[i], data[i + 1], data[i + 2], 255]);
        }
    }
    Some(cv)
}
