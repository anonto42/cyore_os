//! Camera screen snapshots (owner request 2026-12-08, OpenSpec camera-bringup 3.3).
use cyore_proto::{
    AppState, Battery, BatterySource, Hardware, ScreenState, Status, WifiRadio, WifiStatus,
};
use cyore_shell::app::{App, AppEntry, WallTime};
use cyore_shell::camera::CamState;
use cyore_shell::core_client::CoreEvent;
use cyore_ui::components::{Painter, Tab};
use cyore_ui::snapshot::assert_snapshot_in;
use cyore_ui::tokens::BG;
use cyore_ui::{Canvas, Color, Fonts, Icon};
use std::path::{Path, PathBuf};

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn status(apps: &[&str]) -> Status {
    Status {
        battery: Battery {
            percent: Some(62),
            source: BatterySource::VoltageEstimate,
            state: Some("Discharging".into()),
            mv: Some(3920),
            temp_c: Some(34.0),
            low: false,
            time_left_min: None,
            time_to_full_min: None,
            time_calculating: false,
        },
        screen: ScreenState::On,
        brightness: 120,
        orientation: 0,
        rotation_locked: false,
        lid_closed: false,
        wifi: WifiStatus {
            radio: WifiRadio::Up,
            state: Some("COMPLETED".into()),
            ssid: Some("Home".into()),
            ip: Some("192.168.0.100".into()),
            signal_dbm: Some(-58),
            enabled: true,
        },
        hotspot: Default::default(),
        mobile: Default::default(),
        bluetooth: Default::default(),
        lock: Default::default(),
        audio: Default::default(),
        jack: Default::default(),
        vpn: Default::default(),
        phone: Default::default(),
        gps: Default::default(),
        stats: Default::default(),
        apps: apps
            .iter()
            .map(|a| AppState {
                app: a.to_string(),
                running: false,
            })
            .collect(),
        hardware: Hardware {
            touch: "ok".into(),
            gsensor: "ok".into(),
            audio: "unverified".into(),
            bluetooth: "unavailable".into(),
            sd_card: "unavailable".into(),
        },
        notifications: cyore_proto::NotificationsStatus::default(),
    }
}

fn app(w: i32, h: i32) -> App {
    let mut a = App::new(
        w,
        h,
        vec![AppEntry {
            id: "browser".into(),
            name: "Browser".into(),
            icon: Icon::Globe,
        }],
        WallTime::new(14, 22, "Tuesday, 08 December", true),
    );
    a.on_core(&CoreEvent::Status(Box::new(status(&["browser"]))), 0);
    a.active = Tab::Camera;
    a
}

/// A viewfinder-like frame (640x480, the size of an upright sensor frame): sky, ground, a sun.
fn frame() -> Canvas {
    let mut c = Canvas::new(640, 480, Color::hex(0x6fa8dc)).unwrap();
    c.rect(cyore_ui::Rect::new(0, 300, 640, 180), Color::hex(0x5b8c3a));
    c.circle(480.0, 120.0, 50.0, Color::hex(0xf6d55c));
    c
}

fn shot(name: &str, a: &mut App) {
    let (w, h) = (a.frame.w, a.frame.h);
    let mut f =
        Fonts::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../cyore-ui/assets/fonts"))
            .unwrap();
    let mut c = Canvas::new(w as u32, h as u32, BG).unwrap();
    a.render(&mut Painter {
        cv: &mut c,
        fonts: &mut f,
    });
    assert_snapshot_in(&golden(), name, &c);
}

#[test]
fn camera_screen_states() {
    for (w, h, tag) in [(800, 1280, "portrait"), (1280, 800, "landscape")] {
        let mut a = app(w, h);
        a.model.camera.state = CamState::Starting;
        a.model.camera.next_keepalive = 1;
        shot(&format!("camera_starting_{tag}"), &mut a);
        a.model.camera.state = CamState::Live;
        a.model.camera.frame = Some(frame());
        a.model.camera.last = Some("IMG_20261208_101500.jpg".into());
        a.model.camera.last_path = Some("/root/Pictures/IMG_20261208_101500.jpg".into());
        a.model.camera.thumb = frame().scaled(144, 108);
        shot(&format!("camera_live_{tag}"), &mut a);
    }
    let mut a = app(800, 1280);
    a.model.camera.state = CamState::Live;
    a.model.camera.frame = Some(frame());
    a.model.camera.pending = Some(String::new());
    shot("camera_taking_photo", &mut a);
    a.model.camera.pending = None;
    a.model.camera.frame = None;
    a.model.camera.state =
        CamState::Error("the camera is busy (another camera session runs)".into());
    a.model.camera.sensor = cyore_proto::CameraSensor::Sub;
    shot("camera_unavailable", &mut a);
}
