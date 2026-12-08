//! The camera helper as a process: its pid file, liveness, killing it, exit codes in words, and the
//! small state-file writes. Split from camera.rs (owner request 2026-12-08).
use cyore_hw::Root;
use std::path::Path;
use std::process::Child;

/// Why `cyore-camera stream` ended, in words for the app (its exit codes, see the script).
pub fn exit_reason(code: Option<i32>) -> String {
    match code {
        Some(3) => "the camera is busy (another camera session runs)".into(),
        Some(6) => "the camera stopped sending pictures".into(),
        Some(124) => "the camera stopped answering".into(),
        Some(98) => "the camera sandbox could not be set up".into(),
        Some(134) => "the camera library crashed".into(),
        Some(c) => format!("the camera helper failed (exit {c})"),
        None => "the camera helper was killed".into(),
    }
}

/// The camacdk pid from `<dir>/pid` when that process still runs (not a zombie, still camacdk: a
/// reused pid is not ours). busybox `timeout` runs camacdk in its own process group, so it can
/// outlive the script the core started.
pub fn helper_pid(root: &Root, dir: &Path) -> Option<i32> {
    let pid: i32 = std::fs::read_to_string(dir.join("pid"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if pid <= 1 {
        return None;
    }
    let stat = std::fs::read_to_string(root.p(&format!("/proc/{pid}/stat"))).ok()?;
    let (head, tail) = stat.rsplit_once(") ")?;
    let comm = head.split_once(" (")?.1;
    let state = tail.split(' ').next()?;
    (comm == "camacdk" && state != "Z").then_some(pid)
}

/// SIGKILL a pid and its process group (camacdk leads its own group).
pub fn kill_pid(pid: i32) {
    if let Some(p) = rustix::process::Pid::from_raw(pid) {
        let _ = rustix::process::kill_process_group(p, rustix::process::Signal::KILL);
        let _ = rustix::process::kill_process(p, rustix::process::Signal::KILL);
    }
}

/// Kill the script's process group and reap it.
pub fn kill_child(child: &mut Child) {
    kill_pid(child.id() as i32);
    let _ = child.kill();
    let _ = child.wait();
}

pub fn touch(p: &Path) {
    let _ = std::fs::write(p, b"");
}

/// One state line, replaced by rename so the shell never reads half of it.
pub fn write_line(p: &Path, line: &str) {
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, format!("{line}\n")).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

/// EXIF orientation (1, 6, 3, 8) that shows a photo upright as the viewfinder showed it. The
/// sensors' JPEGs need a clockwise turn to be upright with the tablet in its natural portrait
/// position (main 90: checked with a photo 2026-12-08; sub 270: from its preview, which matched the
/// photo turned 90); the screen rotation `orientation` (fbmirror's 0/90/180/270) takes that back.
pub fn exif_orientation(sensor: cyore_proto::CameraSensor, orientation: u16) -> u8 {
    let base = match sensor {
        cyore_proto::CameraSensor::Main => 90,
        cyore_proto::CameraSensor::Sub => 270,
    };
    match (base + 360 - u32::from(orientation % 360)) % 360 {
        90 => 6,
        180 => 3,
        270 => 8,
        _ => 1,
    }
}
