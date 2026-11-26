## 1. Host: fbmirror
- [x] 1.1 `tools/fbmirror/logic.h`: pure `fpstat`/`fps_tick` window counter
- [x] 1.2 `tools/fbmirror/fbmirror.c`: wire `fps_tick` into the present path (after a frame is
      actually drawn to fb0 and panned), log via the existing `say()` stderr convention (already
      redirected to `/var/log/fbmirror.log` by `cyore-session`)
- [x] 1.3 `tools/fbmirror/test_logic.c`: window-open/report/reset cases

## 2. Host: shell
- [x] 2.1 `crates/cyore-shell/src/shared/x11/present.rs`: `CYORE_FPS`-gated frame counter + average
      present wall time, same ~2s window convention as fbmirror

## 3. Host: gate
- [ ] 3.1 `scripts/check.sh` passes (full workspace, clippy, fmt, C cross-build + host logic test)

## 4. Device (tablet reachable; no flashing)
- [ ] 4.1 Deploy; scroll through Settings/launcher for ~30s; confirm `/var/log/fbmirror.log` gains
      periodic frame-count lines and nothing about the UI's behavior changed.
- [ ] 4.2 Run one session with `CYORE_FPS=1` set for `cyore-shell` in `cyore-session`; capture the
      logged frames/sec and average present time during ordinary scrolling.
- [ ] 4.3 Record the real numbers from 4.1/4.2 in `docs/rust/reports/` (or update `docs/plans/52`'s
      stale "12-25 fps, never measured" line) before deciding on the `FBIO_WAITFORVSYNC` probe or
      any further display-pacing work.
