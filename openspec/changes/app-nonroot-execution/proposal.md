# Browsers run as unprivileged users

## Why

Owner request 2026-12-03 ("plan about the code and security of codes on the tab running os ... do those"),
phase 2 after `system-hardening`. Every app on the tablet runs as root, including Firefox, the one program that
parses untrusted network content all day. Firefox's own sandboxes are switched off in the session
(`MOZ_DISABLE_CONTENT_SANDBOX=1` etc.: they need user namespaces/seccomp the vendor 4.19 kernel does not
offer). A compromised tab therefore owns the tablet: every file, the NV backups, partitions, the core's
control socket, the modem.

Measured 2026-12-03 on the device: no users with uid >= 1000 apart from `nobody`; `/root/.mozilla` 88.7 MB;
`/run/pulse/native` 0777 (auth-anonymous); `/tmp/.X11-unix` 1777; `/root` 0700; `/run/cyore`,
`/var/lib/cyore` 0755; no Firefox download-dir pref (default `$HOME/Downloads`); busybox `setpriv` has no
`--reuid`, so the privilege drop needs our own tool.

## What changes

- `cyore-ctl runas USER -- CMD...`: as root, looks USER up in `/etc/passwd`, refuses uid/gid < 10000 (Alpine system accounts and Android's fixed ids 1000-9999), 65534 and
  a home of `/`; sets groups to the user's own group, `setresgid`, `setresuid`, `PR_SET_NO_NEW_PRIVS`; checks
  that root cannot be regained; sets HOME/USER/LOGNAME and execs CMD (same pid). Exit 125/126/127 like
  `timeout`.
- Users `browser` (uid/gid 61000) and `torbrowser` (61001; not 1000/1001: those are Android's `system`/`radio`, and the vendor modem daemon gsm0710muxd runs as 1001 -- found on the device): homes `/home/NAME` 0700, no password, `/sbin/nologin`.
  Created by `build_rootfs.sh`; `cyore-appuser ensure NAME UID` creates them on a tablet whose image predates
  them, plus a runtime dir `/run/cyore/user/NAME` 0700 (the session's `XDG_RUNTIME_DIR` is root's).
- `cyore-browser`: the Browser app. As root: ensures the user, copies `/root/.mozilla` once to
  `/home/browser/.mozilla` (the old one stays as a backup), links `/root/Downloads/Browser` ->
  `/home/browser/Downloads` for the Files app; then `exec cyore-ctl runas browser -- firefox-esr ARGS`.
  Fail-closed: when the user cannot be prepared Firefox does not start at all.
- Every way the normal browser starts goes through it: `apps.json` exec, the catalogue's mime handler
  (`cyore-browser.desktop` instead of `firefox-esr.desktop`, so links from Files and other apps), the core's
  "open map" action.
- `cyore-torbrowser` keeps running as root to start/stop tor and clean up; its Firefox child runs as
  `torbrowser` with the profile handed to that user. Close fix found while testing (older than this change):
  the core's Close app TERMs the launcher and KILLs it 3 s later, so Firefox was orphaned and tor never
  stopped. The launcher now passes the signal to Firefox and leaves a detached job that stops tor once Firefox
  has quit; `browser.pid` is Firefox's own pid. `cyore-tor stop` removes `tor.pid` only if it is still the tor
  it stopped (a tor started meanwhile by the onion VPN keeps its mark).
- `/dev/null`, `zero`, `full`, `random`, `urandom`, `tty`: the boot ramdisk's endless `mdev -s` loop (frozen)
  resets them to 0660 root, so no unprivileged process could open them. `cyore-init` makes 0666 copies on
  `/run/cyore/dev` and bind-mounts them read-only over the `/dev` names; mdev's chmod then fails with EROFS
  (a read-only mount still lets a character device be written).

## Trade-offs (accepted)

- X: Xvfb runs with `-ac` (no X authorisation; local clients only, `-nolisten tcp`). A compromised browser
  can still read the screen and inject keystrokes into other windows, e.g. a root terminal. It can no longer
  read or write root's files or devices directly. Closing this needs X authorisation for the whole session
  (cookie for root apps, none for the browser user) or a separate X server: later change.
- PulseAudio socket stays 0777/anonymous: the browser can play and record sound, as before.
- Downloads land in `/home/browser/Downloads` (visible from Files via the link). Uploads can pick only files
  the browser user can read: files under `/root` must first be copied to `/home/browser/Downloads`.
- The first start after the update copies the old profile (~90 MB, a few seconds).

## Rollback

Change `apps.json`'s browser exec back to `firefox-esr` and the catalogue's desktop back to
`firefox-esr.desktop`; the old profile is untouched in `/root/.mozilla`.

## Out of scope

Other apps (terminal, Files, editors) stay root: they are the owner's tools for the whole system. X
authorisation, PulseAudio auth, per-app cgroups.
