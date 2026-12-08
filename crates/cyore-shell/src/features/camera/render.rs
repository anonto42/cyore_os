//! Camera screen layout and drawing: title row, the viewfinder (black, the frame fitted inside),
//! then the front/back switch, the shutter and the last photo's name. Content coordinates.
use super::model::{CamState, CameraModel};
use crate::app::Target;
use cyore_proto::CameraSensor;
use cyore_ui::components::Painter;
use cyore_ui::layout::Frame;
use cyore_ui::tokens::*;
use cyore_ui::{Align, Canvas, Color, Face, Icon, Rect, Style};

const CONTROLS_H: i32 = 112;
const SHUTTER: i32 = 88;
const SWITCH: i32 = 64;
const CHIP_W: i32 = 168;
const THUMB: i32 = 72;
const BLACK: Color = Color { r: 0, g: 0, b: 0 };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraTarget {
    Shutter,
    Switch,
    Retry,
    /// The last photo's thumbnail: opens the photo.
    Last,
}

pub struct CameraLayout {
    pub back: Rect,
    pub title: Rect,
    pub chip: Rect,
    pub finder: Rect,
    /// Black strip under the viewfinder holding the controls.
    pub controls: Rect,
    pub switch: Rect,
    pub shutter: Rect,
    pub last: Rect,
    pub total: i32,
}

/// `h`: the visible height of the content area (the screen never scrolls unless it is tiny).
pub fn layout(frame: &Frame, h: i32) -> CameraLayout {
    let c = frame.padded();
    let y = SP_4;
    let back = Rect::new(c.x, y, TOUCH_MIN, BUTTON_H);
    let chip = Rect::new(c.right() - CHIP_W, y + (BUTTON_H - 32) / 2, CHIP_W, 32);
    let tx = back.right() + SP_2;
    let title = Rect::new(tx, y, (chip.x - SP_3 - tx).max(80), BUTTON_H);
    let fy = y + BUTTON_H + SP_3;
    let total = h.max(fy + 160 + CONTROLS_H + SP_4);
    let finder = Rect::new(c.x, fy, c.w, total - fy - CONTROLS_H - SP_4);
    let controls = Rect::new(c.x, finder.bottom(), c.w, CONTROLS_H);
    let cy = controls.y + CONTROLS_H / 2;
    let shutter = Rect::new(
        c.x + (c.w - SHUTTER) / 2,
        cy - SHUTTER / 2,
        SHUTTER,
        SHUTTER,
    );
    let switch = Rect::new(c.x + SP_4, cy - SWITCH / 2, SWITCH, SWITCH);
    let last = Rect::new(c.right() - SP_4 - THUMB, cy - THUMB / 2, THUMB, THUMB);
    CameraLayout {
        back,
        title,
        chip,
        finder,
        controls,
        switch,
        shutter,
        last,
        total,
    }
}

/// `w` x `h` scaled to fit inside `r`, centred (the whole frame stays visible).
pub fn fit(w: i32, h: i32, r: Rect) -> Rect {
    if w <= 0 || h <= 0 {
        return r;
    }
    let (fw, fh) = if r.w as i64 * h as i64 <= r.h as i64 * w as i64 {
        (r.w, (r.w as i64 * h as i64 / w as i64) as i32)
    } else {
        ((r.h as i64 * w as i64 / h as i64) as i32, r.h)
    };
    Rect::new(r.x + (r.w - fw) / 2, r.y + (r.h - fh) / 2, fw, fh)
}

pub struct View<'a> {
    pub m: &'a CameraModel,
    pub online: bool,
    pub pressed: Option<Target>,
    pub spinner_deg: u16,
    /// Visible content height (see `layout`).
    pub h: i32,
}

pub fn render(p: &mut Painter, frame: &Frame, v: &View) -> Vec<(Rect, Target)> {
    let l = layout(frame, v.h);
    let m = v.m;
    let mut hits = Vec::new();
    let pr = |t: Target| v.pressed == Some(t);
    p.outline_box(l.back, 0, pr(Target::Back), false, false);
    p.cv.icon(
        Icon::Back,
        l.back.x + (l.back.w - ICON) / 2,
        l.back.y + (l.back.h - ICON) / 2,
        ICON,
        text(),
    );
    hits.push((l.back, Target::Back));
    p.screen_title("Camera", l.title);
    p.outline_box(l.chip, 0, false, false, false);
    let which = match m.sensor {
        CameraSensor::Main => "Back camera",
        CameraSensor::Sub => "Front camera",
    };
    p.text(
        which,
        Style::new(Face::Regular, SIZE_SECONDARY, text()),
        l.chip,
        Align::Center,
    );

    p.cv.rect(l.finder, BLACK);
    p.cv.rect(l.controls, BLACK);
    match (&m.state, &m.frame) {
        (CamState::Error(why), _) => {
            let retry = p.error_state(l.finder, "Camera unavailable", why, "Try again");
            if v.online {
                hits.push((retry, Target::Camera(CameraTarget::Retry)));
            }
        }
        (CamState::Live | CamState::Shooting, Some(f)) => {
            draw_frame(p, f, l.finder);
            if m.state == CamState::Shooting || m.pending.is_some() {
                caption(p, l.finder, "Taking photo...");
            }
        }
        (CamState::Off, _) if !v.online => {
            caption(p, l.finder, "Not connected to the system service");
        }
        _ => {
            let (cx, cy) = l.finder.center();
            p.spinner(cx, cy - 20, 32, v.spinner_deg as f32);
            p.text(
                "Starting camera...",
                Style::new(Face::Regular, SIZE_BODY, Color::hex(0xe6e6e6)),
                Rect::new(l.finder.x, cy + 8, l.finder.w, 28),
                Align::Center,
            );
        }
    }

    let can_switch = v.online && !matches!(m.state, CamState::Shooting) && m.pending.is_none();
    p.round_button(
        l.switch,
        Icon::CameraSwitch,
        pr(Target::Camera(CameraTarget::Switch)),
        false,
    );
    if can_switch {
        hits.push((l.switch, Target::Camera(CameraTarget::Switch)));
    }
    let ready = v.online && m.can_shoot();
    let down = pr(Target::Camera(CameraTarget::Shutter));
    let (cx, cy) = l.shutter.center();
    let ring = if ready { text() } else { text_disabled() };
    p.cv.circle(cx as f32, cy as f32, (SHUTTER / 2) as f32, ring);
    p.cv.circle(cx as f32, cy as f32, (SHUTTER / 2 - 6) as f32, BLACK);
    let inner = if down {
        SHUTTER / 2 - 14
    } else {
        SHUTTER / 2 - 10
    };
    p.cv.circle(cx as f32, cy as f32, inner as f32, ring);
    if ready {
        hits.push((l.shutter, Target::Camera(CameraTarget::Shutter)));
    }
    if m.last_path.is_some() {
        let t = Target::Camera(CameraTarget::Last);
        p.outline_box(l.last, 0, pr(t), false, false);
        let inner = l.last.inset(4);
        match &m.thumb {
            Some(th) => p.cv.draw_scaled(th, fit(th.width(), th.height(), inner)),
            None => p.cv.icon(
                Icon::Image,
                l.last.x + (l.last.w - ICON) / 2,
                l.last.y + (l.last.h - ICON) / 2,
                ICON,
                text(),
            ),
        }
        hits.push((l.last, t));
    }
    hits
}

fn draw_frame(p: &mut Painter, f: &Canvas, finder: Rect) {
    p.cv.draw_scaled(f, fit(f.width(), f.height(), finder));
}

/// A line of text on a dark strip at the bottom of the viewfinder.
fn caption(p: &mut Painter, finder: Rect, s: &str) {
    let r = Rect::new(finder.x, finder.bottom() - 48, finder.w, 48);
    p.cv.rect(r, Tint::new(BLACK, 160));
    p.text(
        s,
        Style::new(Face::Regular, SIZE_BODY, Color::hex(0xf0f0f0)),
        r,
        Align::Center,
    );
}
