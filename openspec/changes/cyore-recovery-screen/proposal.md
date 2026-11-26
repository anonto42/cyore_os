# Cyore recovery screen (rebrand padui, show why, offer a way back)

## Why

Owner request 2026-11-26. The rename to Cyore surfaced the rescue screen twice tonight (a bad
`runtime.conf` carried over from the rename, and a leftover permission bug): it still said
"WALPAD 8G", gave no reason, and the only way back was a full reboot. The owner does not want the
safety net removed (it is what kept the tablet recoverable both times); they want it to look and
behave like a real part of Cyore: branded, says what went wrong, and gets back to the normal
screen on its own once fixed, without the owner finding out some other way.

## What changes

- `tools/padui/padui.c` (freestanding C, no libc, draws straight to `/dev/fb0`; this is the only
  thing guaranteed to run when `cyore-core`/`cyore-shell` cannot): its title changes from
  "WALPAD 8G" to "CYORE". A new screen shows automatically whenever a rescue reason is on disk
  (`/run/cyore/rescue.d/reason`, written by `cyore-rescue`, read from both `/run/cyore/...` and
  `/newroot/run/cyore/...` since padui runs either inside the chroot or, for the no-rootfs and
  boot-health-timeout cases, from the ramdisk outside it):
  - the reason, in plain words;
  - a **Retry** button;
  - a **Diagnostics** button to the existing screens (battery, touch test, button test,
    brightness, status) -- unchanged, still reachable.
  When there is no reason on disk (safe mode, or no rootfs at all), the existing home screen shows
  exactly as it does today.
- **Retry**: writes a flag file (`retry-requested`) instead of killing anything itself (padui has
  no process listing in a no-libc freestanding build without adding raw `getdents64` handling,
  which this proposal does not take on). A small loop added to `cyore-init` (plain POSIX sh, not
  frozen) polls for that flag: clears the rescue markers and the fallback flags, and kills the
  stuck `cyore-session` so its own existing restart loop (`while true; do cyore-session; sleep 3;
  done`) retries on its own, exactly as it would on a fresh boot. padui shows "recovering...",
  polls for `/run/walpad-ok`, and once it appears, stops drawing and blocks forever rather than
  exiting -- so it never gets a chance to redraw over the now-healthy session (true whether it was
  started by `cyore-rescue`'s own restart loop or by the ramdisk's `start_padui`, neither of which
  this proposal touches or needs to touch).
- `config/boot/init-os` (frozen) is not edited. The retry mechanism works the same whether padui
  is running inside the chroot or, un-chrooted, from the ramdisk's own 150 s/no-rootfs fallback.

## Out of scope

- A real process list or arbitrary shell access from padui (would need raw `getdents64`/`execve`
  handling in freestanding C; a bigger, separate proposal if ever wanted).
- Automatic retry with no button press (a crash loop should not retry forever unattended).
- Anything in `config/boot/init-os`, `tools/propshim/` or the CONNSYS block of `cyore-wifi`.

## Device risk

`tools/padui` is the device's last-resort screen; a bug here has no further fallback of its own.
Mitigated by: no behaviour change at all when there is no rescue reason on disk (the common case,
e.g. safe mode); the retry path only ever deletes known flag files and kills one named process
(`cyore-session`, matched by `pkill -x`, never a wildcard); and manual verification on the tablet
(owner request 2026-11-26, device already reachable) before this is considered done, not just a
clean build.

## Secrets impact

None: the reason text comes from `cyore-rescue`, which already redacts its own `clean_reason`
output before writing it; padui only displays it.

## Verification

Host: `tools/padui/build.sh` builds cleanly; a new `tests/shell/padui_retry.sh` covers the
`cyore-init` retry-watcher logic (fake `/run/cyore`, fake `pkill`) without needing the device.
Device (the tablet is reachable tonight): trigger safe mode (hold Volume Down at boot) to see the
unaffected home screen still works; write a test reason file and a `retry-requested` flag by hand
over SSH and confirm the watcher clears it and restarts the session; do not deliberately break
`runtime.conf` again to test the real path, given tonight's count of live incidents already.
