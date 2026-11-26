# Display frame-pacing: measure first, then fix what the numbers show

## Why

Owner request 2026-11-26 (a full-system audit, `docs/plans/53-system-audit-optimization.md` Part
1.C and Part 2.C1/C2). `docs/plans/52-power-drivers-display-cleanup.md`'s `display-60fps` plan
quoted "roughly 12-25 fps, never measured" for the Xvfb -> fbmirror -> fb0 pipeline. Re-auditing
the real code today shows most of that plan already landed (reactive FIFO wake instead of
polling, row-wise diff that skips unchanged frames, a settle delay against torn multi-piece
paints, real double buffering with a flip, a 16ms shell animation clock) apparently from a part of
this session's history that got compacted out. What never landed, in either the old plan or since,
is any actual frame-time number. The old "12-25 fps" figure predates every improvement above and
must not be trusted as a baseline either way.

## What changes

- **`tools/fbmirror`**: a pure, host-testable (`logic.h`/`test_logic.c`, same convention as the
  existing screen-off gate) frame window counter (`fpstat`/`fps_tick`), fed from the one
  `clock_gettime` call already available, logging `fbmirror: N frames in Xms` to its existing log
  (`/var/log/fbmirror.log`, already capped by `cyore-logcap`) every ~2s whenever at least one frame
  was actually presented. Idle periods correctly produce no line (nothing was presented), which is
  itself the expected, informative signal.
- **`crates/cyore-shell`**: a `CYORE_FPS`-gated counter in `shared/x11/present.rs::present()`,
  logging frames-presented and average per-present wall time over the same ~2s window. Off by
  default (one atomic load of overhead when unset); the shell is launched by
  `config/rootfs/usr/local/sbin/cyore-session`, so turning it on for a run is a one-line edit
  there, not a rebuild.
- **Nothing about the pipeline's behavior changes.** This is measurement only.

## Out of scope (gated on what the numbers from this change show)

- Presenting via `FBIOPAN_DISPLAY`/`FBIO_WAITFORVSYNC` instead of the current sysfs string write.
  Whether this MTK fb driver even implements `FBIO_WAITFORVSYNC` is unverified; probing it and
  wiring it in, if present, is the next step once real numbers exist, not part of this change.
- Auditing `crates/cyore-shell/src/app/state/render.rs`/`render_scrolled.rs` for unnecessary
  static-layer repaint cost — a follow-up only if the numbers point there.
- Any change to `fbmirror`'s copy/settle/idle-backoff behavior itself.

## Device risk

None: logging only, to a file already capped by `cyore-logcap`, on a path (`present()`,
`fbmirror`'s main loop) already exercised by every existing host test and the X11 integration
tests in `crates/cyore-shell/tests/x.rs`. No partition is written and nothing is flashed.

## Secrets impact

None.

## Verification

Host: `tools/fbmirror/test.sh` (new `fps_tick` cases: window opens with no report, reports and
resets at the 2000ms boundary, counts only presented-frame calls); `scripts/check.sh` (full
workspace, clippy, fmt, the C cross-build, the shell test suite).

Device (the tablet is reachable): deploy, scroll through Settings and the launcher for ~30s,
confirm `/var/log/fbmirror.log` gains periodic frame-count lines with no behavior change visible
to the owner; run with `CYORE_FPS=1` set for `cyore-shell` in `cyore-session` for one session and
read the resulting numbers back — this is the actual deliverable for the plan's "measure before
changing anything else in this change" step.
