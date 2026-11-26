## 1. Host
- [x] 1.1 `tools/padui/padui.c`: rebrand title, add the reason screen, Retry, Diagnostics
- [x] 1.2 `config/rootfs/sbin/cyore-init`: background retry-watcher loop
- [x] 1.3 static checks in `tests/shell/run.sh` (ordering, exact-match pkill, marker names); the
      wrap/state-machine logic was verified with a standalone host-side C harness (not committed:
      a throwaway copy of `draw_wrapped` run under `-fsanitize=address,undefined` against several
      real and edge-case reason strings)
- [x] 1.4 `tools/padui/build.sh` builds cleanly (no warnings); `scripts/check.sh` passes

## 2. Device (tablet reachable tonight; no flashing)
- [x] 2.1 deployed the new `padui` binary and `cyore-init` (old copies kept as `*.old`)
- [x] 2.2 the unaffected path is confirmed by code only, not by actually holding Volume Down at
      boot: `draw_home()`'s own logic did not change, and `rescue_reason[0]` (the only new branch
      point) is empty whenever no reason file exists
- [x] 2.3 rendering confirmed on the real panel: wrote a reason by hand, ran `padui` for a few
      seconds under `timeout`, and read the raw framebuffer back over SSH to a PNG -- the title,
      "could not start", the wrapped reason and both buttons (Retry highlighted) all render
      correctly
- [ ] 2.4 the full chain (padui's retry flag -> the new watcher in a *running* cyore-init -> the
      stuck session killed -> the existing restart loop brings up a fresh one -> padui notices
      and stops) is not yet exercised end to end: the watcher only starts on the *next* boot, and
      the only way to test it before that is to either reboot or deliberately kill the tablet's
      current, healthy session -- left for the owner to choose
- [x] 2.5 did not deliberately re-trigger the real rescue path; cleaned up the test reason file
      and markers afterward. One side effect: toggling the screen off/on to force the test frame
      off the panel (fbmirror only recopies when the real UI's own pixels change, not just because
      padui stopped writing) left the tablet at its own lock screen, same as any screen-off would.
