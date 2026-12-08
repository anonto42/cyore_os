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
    assert_eq!(cam.shoot(), Err(CameraError::NotRunning));
    assert_eq!(cam.start(CameraSensor::Main), Ok("starting"));
    assert!(root.join("run/cyore/camera/alive").exists());
    assert_eq!(cam.start(CameraSensor::Main), Ok("live"));
    assert_eq!(cam.running(), Some(CameraSensor::Main));
    let path = cam.shoot().unwrap();
    assert!(
        path.starts_with("/root/Pictures/IMG_") && path.ends_with(".jpg"),
        "{path}"
    );
    let host = root.join(path.trim_start_matches('/'));
    assert_eq!(
        read(&root, "run/cyore/camera/cmd"),
        format!("shoot {}", host.display())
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
fn switching_sensor_restarts_the_helper() {
    let (root, mut cam) = rig("switch", "serve");
    assert_eq!(cam.start(CameraSensor::Main), Ok("starting"));
    assert_eq!(cam.start(CameraSensor::Sub), Ok("starting"));
    assert_eq!(cam.running(), Some(CameraSensor::Sub));
    cam.stop(Instant::now());
    settle(&mut cam);
    let calls = read(&root, "calls");
    assert!(calls.ends_with("stream sub"), "{calls}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn helper_failure_becomes_the_reason() {
    let (root, mut cam) = rig("busy", "busy");
    assert_eq!(cam.start(CameraSensor::Sub), Ok("starting"));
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
    assert_eq!(cam.start(CameraSensor::Main), Ok("starting"));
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
        cam.start(CameraSensor::Main),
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
    assert!(exit_reason(None).contains("killed"));
}
