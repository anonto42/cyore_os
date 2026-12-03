//! `cyore-ctl subreap -- CMD [ARGS...]` (owner request 2026-12-03, change system-hardening).
//!
//! The ramdisk's PID 1 (frozen `config/boot`) never reaps, so every orphan of ours (a detached tor, Firefox
//! helpers left behind by a killed parent, ...) stayed a zombie until reboot. This wrapper marks itself the
//! child subreaper (`PR_SET_CHILD_SUBREAPER`): orphans anywhere below it are reparented to it instead of to
//! PID 1, and it reaps them. It runs CMD, forwards TERM/INT/HUP to it, and exits with CMD's status (128+sig
//! when CMD was killed) as soon as CMD exits; orphans still alive then go to PID 1 as before.
//! Exit 127: CMD not found, 126: it could not be started, 125: no CMD given.
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};

static PENDING: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(sig: libc::c_int) {
    PENDING.store(sig, Ordering::SeqCst);
}

fn decode(status: libc::c_int) -> i32 {
    if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else if libc::WIFSIGNALED(status) {
        128 + libc::WTERMSIG(status)
    } else {
        1
    }
}

pub fn subreap_cmd(args: &[String]) -> i32 {
    let args = match args.first().map(String::as_str) {
        Some("--") => &args[1..],
        _ => args,
    };
    let Some(prog) = args.first() else { return 125 };
    // SAFETY: plain syscalls; the handler only stores into an atomic. No SA_RESTART, so a signal interrupts
    // the blocking waitpid below with EINTR and is forwarded there.
    unsafe {
        // not fatal: without it the command still runs, orphans just go to PID 1 as before
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0);
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            libc::sigemptyset(&mut sa.sa_mask);
            sa.sa_flags = 0;
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
    let mut cmd = Command::new(prog);
    cmd.args(&args[1..]);
    // exec resets caught signals to their defaults; nothing else is inherited from the handlers
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return 127,
        Err(_) => return 126,
    };
    let main = child.id() as libc::pid_t;
    // the std handle is never waited on: this loop reaps the main child too
    std::mem::forget(child);
    loop {
        let mut status: libc::c_int = 0;
        // SAFETY: waitpid with a valid out pointer
        let r = unsafe { libc::waitpid(-1, &mut status, 0) };
        if r == main {
            return decode(status);
        }
        if r > 0 {
            continue; // an orphan: reaped, nothing else to do
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::EINTR) => {
                let sig = PENDING.swap(0, Ordering::SeqCst);
                if sig != 0 {
                    // SAFETY: kill on the pid we started
                    unsafe { libc::kill(main, sig) };
                }
            }
            // no child left at all (cannot happen while main runs): give up cleanly
            _ => return 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_command() {
        assert_eq!(subreap_cmd(&[]), 125);
        assert_eq!(subreap_cmd(&["--".into()]), 125);
    }

    #[test]
    fn decodes_exit_and_signal() {
        assert_eq!(decode(7 << 8), 7);
        assert_eq!(decode(15), 143);
    }
}
