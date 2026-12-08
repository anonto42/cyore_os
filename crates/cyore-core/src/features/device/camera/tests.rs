use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Fake `cyore-camera`: records its argv, then behaves per $CYORE_ROOT/mode:
/// "serve" waits for `stop` in the cmd file (writes state off), "busy" exits 3,
/// "hang" ignores everything.
const FAKE: &str = r#"#!/bin/sh
R=$CYORE_ROOT
D=$R/run/cyore/camera
echo "$*" >> "$R/calls"
case $(cat "$R/mode" 2>/dev/null) in
  busy) exit 3 ;;
  hang) while :; do sleep 1; done ;;
esac
echo "live $2 480x640" > "$D/state"
i=0
while [ $i -lt 100 ]; do
  if [ "$(cat "$D/cmd" 2>/dev/null)" = stop ]; then echo off > "$D/state"; exit 0; fi
  sleep 0.05; i=$((i+1))
done
exit 0
"#;

fn rig(tag: &str, mode: &str) -> (PathBuf, Camera) {
    let root = std::env::temp_dir().join(format!("cyore-cam-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let script = root.join(SCRIPT.trim_start_matches('/'));
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("var/log")).unwrap();
    std::fs::write(&script, FAKE).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(root.join("mode"), mode).unwrap();
    let cam = Camera::new(&Root::new(&root));
    (root, cam)
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Tick until the helper ended (bounded).
fn settle(cam: &mut Camera) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if cam.tick(Instant::now()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("camera helper did not end");
}

#[test]
fn start_keepalive_shoot_stop() {
    let (root, mut cam) = rig("flow", "serve");
    assert_eq!(cam.shoot(0), Err(CameraError::NotRunning));
    assert_eq!(
        cam.start(CameraSensor::Main, Instant::now()),
        Ok("starting")
    );
    assert!(root.join("run/cyore/camera/alive").exists());
    assert_eq!(cam.start(CameraSensor::Main, Instant::now()), Ok("live"));
    assert_eq!(cam.running(), Some(CameraSensor::Main));
    let path = cam.shoot(0).unwrap();
    assert!(
        path.starts_with("/root/Pictures/IMG_") && path.ends_with(".jpg"),
        "{path}"
    );
    let host = root.join(path.trim_start_matches('/'));
    assert_eq!(
        read(&root, "run/cyore/camera/cmd"),
        format!("shoot {} 6", host.display()),
        "main at the natural orientation: EXIF 6 (turn 90 clockwise)"
    );
    assert!(root.join("root/Pictures").is_dir());
    assert_eq!(cam.stop(Instant::now()), "stopping");
    assert_eq!(cam.running(), None);
    settle(&mut cam);
    assert_eq!(read(&root, "run/cyore/camera/state"), "off");
    assert_eq!(cam.stop(Instant::now()), "off");
    assert_eq!(read(&root, "calls"), "stream main");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn switching_sensor_waits_for_the_old_helper_to_end() {
    let (root, mut cam) = rig("switch", "serve");
    assert_eq!(
        cam.start(CameraSensor::Main, Instant::now()),
        Ok("starting")
    );
    // the fake writes its first state line when it runs
    let t = Instant::now();
    while read(&root, "run/cyore/camera/state") != "live main 480x640" {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(cam.start(CameraSensor::Sub, Instant::now()), Ok("starting"));
    // asked to stop, not killed, and no second helper beside it
    assert_eq!(read(&root, "run/cyore/camera/cmd"), "stop");
    assert_eq!(cam.running(), None);
    assert_eq!(read(&root, "calls"), "stream main");
    let t = Instant::now();
    while cam.running() != Some(CameraSensor::Sub) {
        assert!(t.elapsed() < Duration::from_secs(10), "sub never started");
        cam.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(read(&root, "calls"), "stream main\nstream sub");
    // the keepalive for the new sensor is just that
    assert_eq!(cam.start(CameraSensor::Sub, Instant::now()), Ok("live"));
    cam.stop(Instant::now());
    settle(&mut cam);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_camacdk_left_running_is_waited_for_then_killed() {
    let (root, mut cam) = rig("orphan", "serve");
    cam.set_stop_grace(Duration::from_millis(200));
    // an orphaned camacdk from an earlier session: a real process, named camacdk in our fake /proc
    let mut orphan = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let pid = orphan.id();
    let d = root.join("run/cyore/camera");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("pid"), format!("{pid}\n")).unwrap();
    let pd = root.join(format!("proc/{pid}"));
    std::fs::create_dir_all(&pd).unwrap();
    std::fs::write(
        pd.join("stat"),
        format!("{pid} (camacdk) S 1 {pid} {pid} 0"),
    )
    .unwrap();
    let t0 = Instant::now();
    assert_eq!(cam.start(CameraSensor::Main, t0), Ok("starting"));
    assert!(!cam.tick(t0), "waits while the old one may still close");
    assert_eq!(read(&root, "calls"), "", "nothing started beside it");
    cam.tick(t0 + Duration::from_millis(300));
    assert!(orphan.wait().is_ok(), "killed after the grace period");
    std::fs::write(
        pd.join("stat"),
        format!("{pid} (camacdk) Z 1 {pid} {pid} 0"),
    )
    .unwrap();
    cam.tick(t0 + Duration::from_millis(400));
    assert_eq!(cam.running(), Some(CameraSensor::Main));
    cam.set_stop_grace(Duration::from_millis(50));
    cam.stop(Instant::now());
    settle(&mut cam);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn photos_record_the_orientation_they_were_seen_in() {
    // main: 90 clockwise at the natural (portrait) orientation; the screen rotation takes it back
    assert_eq!(exif_orientation(CameraSensor::Main, 0), 6);
    assert_eq!(exif_orientation(CameraSensor::Main, 90), 1);
    assert_eq!(exif_orientation(CameraSensor::Main, 180), 8);
    assert_eq!(exif_orientation(CameraSensor::Main, 270), 3);
    assert_eq!(exif_orientation(CameraSensor::Sub, 0), 8);
    assert_eq!(exif_orientation(CameraSensor::Sub, 90), 3);
    assert_eq!(exif_orientation(CameraSensor::Sub, 270), 1);
    assert_eq!(exif_orientation(CameraSensor::Sub, 450), 3, "450 is 90");
}

#[test]
fn helper_failure_becomes_the_reason() {
    let (root, mut cam) = rig("busy", "busy");
    assert_eq!(cam.start(CameraSensor::Sub, Instant::now()), Ok("starting"));
    settle(&mut cam);
    assert_eq!(
        read(&root, "run/cyore/camera/state"),
        format!("error {}", exit_reason(Some(3)))
    );
    assert_eq!(cam.running(), None);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn stuck_helper_is_killed_after_the_grace() {
    let (root, mut cam) = rig("hang", "hang");
    cam.set_stop_grace(Duration::from_millis(200));
    assert_eq!(
        cam.start(CameraSensor::Main, Instant::now()),
        Ok("starting")
    );
    let t0 = Instant::now();
    cam.stop(t0);
    assert!(!cam.tick(t0));
    assert!(cam.tick(t0 + Duration::from_millis(300)));
    assert_eq!(read(&root, "run/cyore/camera/state"), "off");
    assert!(!cam.tick(Instant::now()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_script_is_reported() {
    let (root, mut cam) = rig("missing", "serve");
    std::fs::remove_file(root.join(SCRIPT.trim_start_matches('/'))).unwrap();
    assert_eq!(
        cam.start(CameraSensor::Main, Instant::now()),
        Err(CameraError::Failed("cyore-camera is not installed".into()))
    );
    assert_eq!(
        read(&root, "run/cyore/camera/state"),
        "error cyore-camera is not installed"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn exit_reasons_are_words() {
    assert!(exit_reason(Some(124)).contains("stopped answering"));
    assert!(exit_reason(Some(98)).contains("sandbox"));
    assert!(exit_reason(Some(5)).contains("exit 5"));
    assert!(exit_reason(Some(134)).contains("crashed"));
    assert!(exit_reason(None).contains("killed"));
}
