//! Camera screen (owner request 2026-12-08, OpenSpec camera-bringup 3.3).
use super::*;
use crate::camera::worker::Event;
use crate::camera::{CamState, CameraTarget};
use cyore_proto::{CameraAction, CameraSensor};

fn open_camera(app: &mut App) -> Outcome {
    let i = app
        .model
        .apps
        .iter()
        .position(|t| t.id == "camera")
        .unwrap();
    let out = tap(app, Target::AppTile(i));
    assert_eq!(app.active, Tab::Camera);
    out
}

fn frame() -> Canvas {
    Canvas::new(
        64,
        48,
        cyore_ui::Color {
            r: 200,
            g: 90,
            b: 40,
        },
    )
    .unwrap()
}

fn live(app: &mut App) {
    assert!(app.on_camera(Event::State("live main 480x640".into())));
    assert!(app.on_camera(Event::Frame(frame())));
    render(app);
}

#[test]
fn opening_starts_the_back_camera_and_leaving_stops_it() {
    let mut app = online();
    let out = open_camera(&mut app);
    assert!(
        out.cmds
            .contains(&Cmd::Camera(CameraAction::Start, Some(CameraSensor::Main))),
        "{:?}",
        out.cmds
    );
    assert_eq!(app.model.camera.state, CamState::Starting);
    assert!(app.camera_open());
    let out = tap(&mut app, Target::Back);
    assert_eq!(app.active, Tab::Home);
    assert!(out.cmds.contains(&Cmd::Camera(CameraAction::Stop, None)));
    assert_eq!(app.model.camera.next_keepalive, 0);
    assert!(!app.camera_open());
}

#[test]
fn keepalive_repeats_start_while_open() {
    let mut app = online();
    open_camera(&mut app);
    let due = app.model.camera.next_keepalive;
    assert!(app.next_deadline().is_some_and(|d| d <= due));
    app.tick(due - 1);
    assert!(app.take_cmds().is_empty());
    app.tick(due);
    assert_eq!(
        app.take_cmds(),
        vec![Cmd::Camera(CameraAction::Start, Some(CameraSensor::Main))]
    );
    // a session that ended on its own (screen off) comes back soon, not after 10 s
    live(&mut app);
    app.now = due + 100;
    assert!(app.on_camera(Event::State("off".into())));
    assert!(app.model.camera.next_keepalive <= due + 100 + 2_000);
    // an error is not retried by itself
    assert!(app.on_camera(Event::State("error the camera is busy".into())));
    app.tick(due + 60_000);
    assert!(app.take_cmds().is_empty());
}

#[test]
fn shutter_takes_one_photo_at_a_time_and_reports_it() {
    let mut app = online();
    app.on_core(
        &CoreEvent::Status(Box::new(status(
            120,
            &[("browser", false), ("gpicview", false)],
        ))),
        0,
    );
    open_camera(&mut app);
    // not live yet: the shutter has no hit area
    assert!(!app
        .content_hits
        .iter()
        .any(|(_, t)| *t == Target::Camera(CameraTarget::Shutter)));
    live(&mut app);
    assert!(app.model.camera.frame.is_some());
    let out = tap(&mut app, Target::Camera(CameraTarget::Shutter));
    assert_eq!(out.cmds, vec![Cmd::Camera(CameraAction::Shoot, None)]);
    assert!(!app.model.camera.can_shoot());
    app.note_sent(40, &out.cmds[0]);
    reply(
        &mut app,
        40,
        json!({"path": "/root/Pictures/IMG_20261208_101500.jpg"}),
    );
    assert_eq!(
        app.model.camera.pending.as_deref(),
        Some("/root/Pictures/IMG_20261208_101500.jpg")
    );
    assert!(app.on_camera(Event::Shot(
        "ok /root/Pictures/IMG_20261208_101500.jpg 828276".into()
    )));
    let t = app.model.toast.as_ref().unwrap();
    assert_eq!(t.text, "Saved to Pictures: IMG_20261208_101500.jpg");
    assert!(app.model.camera.can_shoot());
    assert!(
        app.model.camera.thumb.is_some(),
        "the frame at the press is the thumbnail"
    );
    // the thumbnail opens the photo in the image viewer
    render(&mut app);
    let out = tap(&mut app, Target::Camera(CameraTarget::Last));
    assert_eq!(
        out.cmds,
        vec![
            Cmd::LaunchFile {
                app: "gpicview".into(),
                path: "/root/Pictures/IMG_20261208_101500.jpg".into()
            },
            Cmd::MediaRemember("/root/Pictures/IMG_20261208_101500.jpg".into())
        ]
    );
}

#[test]
fn a_refused_shot_and_a_failed_start_are_shown() {
    let mut app = online();
    open_camera(&mut app);
    live(&mut app);
    let out = tap(&mut app, Target::Camera(CameraTarget::Shutter));
    app.note_sent(41, &out.cmds[0]);
    reply_err(&mut app, 41, "refused", "the camera is not open");
    assert!(app.model.toast.as_ref().unwrap().text.contains("not open"));
    assert!(app.model.camera.pending.is_none());
    app.note_sent(
        42,
        &Cmd::Camera(CameraAction::Start, Some(CameraSensor::Main)),
    );
    reply_err(&mut app, 42, "internal", "cyore-camera is not installed");
    assert_eq!(
        app.model.camera.state,
        CamState::Error("cyore-camera is not installed".into())
    );
    // Try again starts it once more
    let out = tap(&mut app, Target::Camera(CameraTarget::Retry));
    assert!(out
        .cmds
        .contains(&Cmd::Camera(CameraAction::Start, Some(CameraSensor::Main))));
    assert_eq!(app.model.camera.state, CamState::Starting);
}

#[test]
fn switch_moves_to_the_front_camera_and_drops_the_old_frame() {
    let mut app = online();
    open_camera(&mut app);
    live(&mut app);
    let out = tap(&mut app, Target::Camera(CameraTarget::Switch));
    assert!(out
        .cmds
        .contains(&Cmd::Camera(CameraAction::Start, Some(CameraSensor::Sub))));
    assert_eq!(app.model.camera.sensor, CameraSensor::Sub);
    assert!(app.model.camera.frame.is_none());
    // the old helper ends and writes "off": still starting, no error, no restart storm
    assert!(!app.on_camera(Event::State("off".into())));
    assert_eq!(app.model.camera.state, CamState::Starting);
    // a frame before the new session is live is ignored
    assert!(!app.on_camera(Event::Frame(frame())));
}

#[test]
fn events_are_ignored_when_the_screen_is_closed() {
    let mut app = online();
    assert!(!app.on_camera(Event::State("live main 1x1".into())));
    assert!(!app.on_camera(Event::Frame(frame())));
}

#[test]
fn camera_command_wire_format() {
    assert_eq!(
        Cmd::Camera(CameraAction::Start, Some(CameraSensor::Sub)).request(),
        ("camera", json!({"action": "start", "sensor": "sub"}))
    );
    assert_eq!(
        Cmd::Camera(CameraAction::Shoot, None).request(),
        ("camera", json!({"action": "shoot"}))
    );
}
