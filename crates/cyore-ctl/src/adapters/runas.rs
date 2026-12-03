//! `cyore-ctl runas USER -- CMD [ARGS...]` (owner request 2026-12-03, change app-nonroot-execution).
//!
//! Drops from root to an app user and execs CMD: supplementary groups cleared to the user's own group, gid,
//! then uid, then no_new_privs (a setuid binary cannot bring root back). Only users with uid/gid >= 10000 are
//! accepted: never root or an Alpine system account, and never one of Android's fixed ids (1000-9999: the
//! vendor daemons keep them, e.g. gsm0710muxd runs as 1001 = AID_RADIO). Fail-closed: if any step fails, or the process could still
//! regain root afterwards, it exits 126 and CMD never runs. HOME, USER and LOGNAME are set from passwd; the
//! rest of the environment (DISPLAY, proxy, theme) passes through.
//! Exit 125: usage, 126: refused or the drop failed, 127: CMD not found.
use cyore_hw::Root;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// The smallest uid/gid accepted: above Alpine's system accounts and Android's AIDs (1000-9999).
pub const MIN_UID: u32 = 10000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub home: String,
}

/// One user from passwd text.
pub fn lookup(passwd: &str, name: &str) -> Option<User> {
    passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        if f.len() < 7 || f[0] != name {
            return None;
        }
        Some(User {
            name: f[0].to_string(),
            uid: f[2].parse().ok()?,
            gid: f[3].parse().ok()?,
            home: f[5].to_string(),
        })
    })
}

/// Why a user may not be used (None: acceptable).
pub fn refuse(u: &User) -> Option<&'static str> {
    if u.uid < MIN_UID || u.gid < MIN_UID {
        Some("not an app user (uid/gid below 10000)")
    } else if u.uid == 65534 {
        Some("nobody is not an app user")
    } else if !u.home.starts_with('/') || u.home == "/" {
        Some("the user has no home directory")
    } else {
        None
    }
}

fn drop_to(u: &User) -> Result<(), String> {
    let gid = u.gid as libc::gid_t;
    // SAFETY: plain syscalls with valid arguments; order is groups, gid, uid (after setuid the others fail)
    unsafe {
        if libc::setgroups(1, &gid) != 0 {
            return Err(format!("setgroups: {}", std::io::Error::last_os_error()));
        }
        if libc::setresgid(gid, gid, gid) != 0 {
            return Err(format!("setgid: {}", std::io::Error::last_os_error()));
        }
        let uid = u.uid as libc::uid_t;
        if libc::setresuid(uid, uid, uid) != 0 {
            return Err(format!("setuid: {}", std::io::Error::last_os_error()));
        }
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(format!("no_new_privs: {}", std::io::Error::last_os_error()));
        }
        // the drop must be irreversible
        if libc::getuid() == 0 || libc::geteuid() == 0 || libc::setuid(0) == 0 {
            return Err("still able to become root".into());
        }
    }
    Ok(())
}

pub fn runas_cmd(args: &[String], root: &Root) -> i32 {
    let Some(name) = args.first() else { return 125 };
    let rest = &args[1..];
    let rest = match rest.first().map(String::as_str) {
        Some("--") => &rest[1..],
        _ => rest,
    };
    let Some(prog) = rest.first() else { return 125 };
    let passwd = std::fs::read_to_string(root.p("/etc/passwd")).unwrap_or_default();
    let Some(u) = lookup(&passwd, name) else {
        eprintln!("runas: no user {name}");
        return 126;
    };
    if let Some(why) = refuse(&u) {
        eprintln!("runas: {name}: {why}");
        return 126;
    }
    if let Err(e) = drop_to(&u) {
        eprintln!("runas: {name}: {e}");
        return 126;
    }
    let err = Command::new(prog)
        .args(&rest[1..])
        .env("HOME", &u.home)
        .env("USER", &u.name)
        .env("LOGNAME", &u.name)
        .exec();
    eprintln!("runas: {prog}: {err}");
    if err.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PW: &str = "root:x:0:0:root:/root:/bin/sh\ntor:x:104:104:tor:/var/lib/tor:/sbin/nologin\nbrowser:x:61000:61000:Browser:/home/browser:/sbin/nologin\nradio:x:1001:1001:radio:/home/radio:/sbin/nologin\nnobody:x:65534:65534:nobody:/:/sbin/nologin\nbad:x:61002:61002:x::/sbin/nologin\n";

    #[test]
    fn lookup_and_refusals() {
        let b = lookup(PW, "browser").unwrap();
        assert_eq!(
            (b.uid, b.gid, b.home.as_str()),
            (61000, 61000, "/home/browser")
        );
        assert_eq!(refuse(&b), None);
        assert!(refuse(&lookup(PW, "root").unwrap()).is_some());
        assert!(refuse(&lookup(PW, "tor").unwrap()).is_some());
        assert!(
            refuse(&lookup(PW, "radio").unwrap()).is_some(),
            "Android AID"
        );
        assert!(refuse(&lookup(PW, "nobody").unwrap()).is_some());
        assert!(refuse(&lookup(PW, "bad").unwrap()).is_some());
        assert_eq!(lookup(PW, "brow"), None);
    }

    #[test]
    fn usage_and_refusals_never_run_the_command() {
        let dir = std::env::temp_dir().join(format!("runas-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("etc")).unwrap();
        std::fs::write(dir.join("etc/passwd"), PW).unwrap();
        let r = Root::new(&dir);
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(runas_cmd(&a(&[]), &r), 125);
        assert_eq!(runas_cmd(&a(&["browser", "--"]), &r), 125);
        assert_eq!(runas_cmd(&a(&["nosuch", "--", "true"]), &r), 126);
        assert_eq!(runas_cmd(&a(&["root", "--", "true"]), &r), 126);
        assert_eq!(runas_cmd(&a(&["tor", "--", "true"]), &r), 126);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
