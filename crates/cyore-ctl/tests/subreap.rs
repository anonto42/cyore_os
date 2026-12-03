//! `cyore-ctl subreap` end to end (change system-hardening): an orphan below the wrapper is reparented to it
//! and reaped; the command's status and TERM are passed through.
use std::process::Command;
use std::time::{Duration, Instant};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cyore-ctl")
}

fn ppid(pid: u32) -> Option<u32> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    s.lines()
        .find_map(|l| l.strip_prefix("PPid:"))
        .and_then(|v| v.trim().parse().ok())
}

#[test]
fn orphans_are_reparented_and_reaped_and_status_passes_through() {
    let dir = std::env::temp_dir().join(format!("subreap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("orphan.pid");
    // the inner sh exits at once, leaving `sleep 1` behind as an orphan
    let script = format!(
        "sh -c 'sleep 1 & echo $! > {}'; sleep 2; exit 7",
        f.display()
    );
    let mut w = Command::new(bin())
        .args(["subreap", "--", "sh", "-c", &script])
        .spawn()
        .unwrap();
    let t = Instant::now();
    let orphan = loop {
        if let Some(p) = std::fs::read_to_string(&f)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            if ppid(p) == Some(w.id()) {
                break p;
            }
        }
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "orphan never reparented to the subreaper"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    // after it exits it must not linger as a zombie of the wrapper
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        !std::path::Path::new(&format!("/proc/{orphan}")).exists(),
        "orphan {orphan} was not reaped"
    );
    assert_eq!(w.wait().unwrap().code(), Some(7));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn term_is_forwarded_and_missing_commands_fail() {
    let mut w = Command::new(bin())
        .args(["subreap", "--", "sleep", "30"])
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let t = Instant::now();
    unsafe { libc::kill(w.id() as i32, libc::SIGTERM) };
    assert_eq!(w.wait().unwrap().code(), Some(143));
    assert!(t.elapsed() < Duration::from_secs(3));
    let st = Command::new(bin())
        .args(["subreap", "--", "no-such-program-cyore"])
        .status()
        .unwrap();
    assert_eq!(st.code(), Some(127));
}
