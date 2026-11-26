# 53: Full-system audit — security, scheduling, display pacing, package manager

The owner asked for this on 2026-11-26: a full audit of the current system, researched against
what comparable OSes (postmarketOS, Ubuntu Touch, Android) do for security, scheduling/DSA-level
optimization, UI smoothness, and app installation — then a plan, then the implementation.

Four parallel audits ran against the real code (not generic advice). The headline result: **three
of the four areas are already mostly built** (package manager, Sleep/CPU profiles, most of the
60fps display work) — this session had already done most of it in a part of history that got
compacted out. What's below is the real remaining gap, not a redesign.

Device risk for every item here: no partition is written, nothing is flashed, everything ships
over SSH. Track A (non-root execution) is the one item with real blast radius — it changes how
every app is launched and could, if careless, repeat the SSH-lockout-style incident from the
rename work. It is sequenced last and is staged (Firefox only, first) for that reason.

---

## Part 1: Audit findings

### A. Security (full report: see session log; condensed here)

**The one finding that matters:** nothing drops privileges. There is no non-root user anywhere in
`config/rootfs` (no `adduser`/`useradd`, no `/etc/passwd` entry). Every launched app — Firefox,
terminal, files, code editor — is spawned by `crates/cyore-core/src/features/device/apps/process.rs:159`
with no uid/gid drop. The control socket is correctly `0600` root-only
(`crates/cyore-core/src/app/daemon.rs:127-131`), but that buys nothing: a compromised Firefox (the
one app on this device that parses untrusted network content) is already root and can open
`/run/cyore/control.sock` itself and issue `power poweroff`, `lock_clear`, `storage_mount` of any
device, etc.

Everything else checked out clean: socket bind has no stale-socket hijack window, secrets
(`hotspot.conf`, `wpa_supplicant.conf`, VPN store) are correctly permissioned and never logged, no
`curl|sh` patterns anywhere, `Cargo.lock` is pinned, no shell-construction bugs beyond the two
already fixed this session (storage/hotplug). Dropbear is pubkey-only (good) with no rate limiting
(minor, low value given ed25519-only auth).

Sandboxing comparison: postmarketOS and Ubuntu Touch run apps as a distinct non-root user at
minimum (Ubuntu Touch adds AppArmor; Android adds a unique UID + SELinux). Full per-app AppArmor/
SELinux is the wrong weight class for a handful of trusted, image-bundled apps on a single-user
device with a bespoke non-systemd init. The right-sized target is simply: **stop running
everything as root.**

### B. Performance / scheduling

1. **Confirmed, highest-confidence fix:** `crates/cyore-core/src/domain/brain.rs:316-323` wakes
   the main loop every 40ms (`GESTURE_TICK`) *whenever the screen is on*, not just while a
   long-press/double-tap gesture timer is actually armed. Every one of those wakeups calls
   `loadavg()` (`crates/cyore-hw/src/adapters/sysfs.rs:63-69`, a `/proc/loadavg` read) — 25
   times/second, forever, screen-on, regardless of touch activity. This directly undercuts the
   Idle/Off CPU profile work: the device never actually looks idle to itself while the screen is
   lit.
2. No per-app cgroup CPU containment exists (`features/device/apps/process.rs`/`registry.rs`: zero
   `nice`/`ionice`/cgroup hits). A runaway background app has no backstop against starving the
   foreground shell's frame budget. The freezer-cgroup tmpfs mount (already set up for Sleep) has
   a free mount point for a `cpu` subsystem alongside it — additive, not a new mechanism.
3. zram was already designed and partially measured (`docs/rust/reports/M8.md`); the measurement
   was never finished on the tablet. Re-run `scripts/device/measure_firefox_mem.sh`, don't
   redesign.
4. I/O scheduler is already correct (`none` on `mmcblk0`, set in `cyore-init:162`). No action.

### C. Display / 60Hz smoothness

The `display-60fps` plan in `docs/plans/52` (section Part 2.E) is stale — it describes a
12-25fps, no-damage-tracking, no-double-buffering pipeline. That pipeline no longer exists.
Re-auditing `tools/fbmirror/fbmirror.c` and `crates/cyore-shell/src/shared/x11/present.rs` today
shows: reactive wake via a `/run/cyore/fbwake` FIFO (not polling), row-wise diff that skips
unchanged frames, a settle delay that avoids torn multi-piece paints, real double buffering with
sysfs-pan flip, damage-rect-only transfer from the shell, and a 16ms animation clock
(`crates/cyore-shell/src/app/state/model.rs:29`) already tied to present. Most of steps 1-3 of the
old plan are done.

**What's actually still open:**
1. **No frame-time instrumentation exists at all.** No FPS counter in fbmirror, no `CYORE_FPS` in
   the shell. Nobody can say whether this pipeline holds 55-60fps or something worse — the old
   "12-25fps" number predates every improvement above and should not be trusted either way. This
   is the top-priority item: measure before changing anything else.
2. `fbmirror.c` still presents via a sysfs string write to `/sys/class/graphics/fb0/pan`, never
   `FBIOPAN_DISPLAY`/`FBIO_WAITFORVSYNC`. Whether this MTK fb driver even implements
   `FBIO_WAITFORVSYNC` is unverified — probe on-device before committing to an ioctl switch.
3. `scripts/build_rootfs.sh:73-75` still only rebuilds `tools/fbmirror` (and padui, dmlinear) if
   the binary is *missing*, so a source change can silently ship a stale binary. Cheap, safe,
   unambiguous fix.
4. Unaudited: whether `crates/cyore-shell/src/app/state/render.rs` re-rasterizes static layers
   (wallpaper, top bar) every frame even when the damaged region is small. Follow-up only, once
   real frame-time numbers exist to show it's worth doing.

### D. Package manager / app installation

Already fully built under OpenSpec change `app-catalogue-manager` (unarchived): a curated,
29-entry `catalogue.json` of apk packages, installed via a dedicated helper `cyore-pkg` that runs
with an empty environment, its own process group, a timeout, and hard-refuses a protected-package
blocklist (busybox, openrc, xorg-server, cyore\*, etc.) — never passes `--allow-untrusted`, so
apk's own repo-signature verification stays the one real supply-chain control. IPC commands take
only a catalogue `id`, never a raw package name, validated at the proto layer
(`validate.rs:194,201`). Installed apps register to `/var/lib/cyore/apps.d/<id>.json` and the Apps
list updates live, no reboot.

**This is not a design or implementation gap — it's a verification gap.**
`openspec/changes/app-catalogue-manager/tasks.md` section 1 (host) is fully checked; section 2
(device) is not: install/uninstall round-trip, an interrupted install (Wi-Fi dropped mid-`apk
add`) leaving a consistent `apps.json`, and a free-space-refusal test. Same shape as the
already-pending Sleep/CPU-profile device verification from this session — schedule it there, not
as new work.

Open security question worth carrying into Track A: packages installed this way run as root today
(same as everything else). Once Track A exists, decide whether installed apps land on the new
non-root UID too.

---

## Part 2: Plan

### B1. Fix the 40ms/loadavg wakeup gate — direct fix, no OpenSpec (one bug)

Gate `GESTURE_TICK` cadence behind "a gesture timer is actually armed" (expose a
`timer_pending()`-style check from the key-gesture logic module) instead of screen-on alone;
otherwise fall back to the uncapped `self.power.poll_interval_ms()`. Pure domain-logic change in
`crates/cyore-core/src/domain/brain.rs` and whichever gesture module owns the timer state. Add a
unit test asserting the tick interval widens once no timer is pending.

### C3. Fix `build_rootfs.sh`'s stale-binary rebuild gate — direct fix, no OpenSpec (one script)

Rebuild `tools/fbmirror` (and padui, dmlinear) whenever their sources are newer than the built
binary, not only when the binary is missing.

### C1/C2. `display-frame-pacing` — OpenSpec change (small/moderate)

1. Frame-time instrumentation: a counter in `fbmirror.c` (frames presented/sec, copy+pan
   duration), a `CYORE_FPS=1` log in the shell's present path. Land this first and actually run it
   on the tablet before anything else in this change.
2. Probe `FBIO_WAITFORVSYNC` support on-device via a throwaway ioctl call; only wire it into
   `fbmirror.c`'s present step if the probe succeeds. If it doesn't exist on this kernel, close
   that part of the change as "not supported here" rather than leaving it open.
3. Follow-up only if the numbers from step 1 show it's worth it: audit
   `render.rs`/`render_scrolled.rs` for unnecessary static-layer repaint cost.

### B2. `app-cpu-priority` — OpenSpec change (moderate)

Per-app cgroup `cpu.shares` (cgroup v1, same tmpfs mount point the freezer subsystem already
uses) giving the foreground app a higher share than background ones. Written in
`features/device/apps/registry.rs` at launch time, alongside the existing PID tracking used by
Sleep's freeze/thaw. No new subsystem category, no new mount.

### B3. zram measurement — device task, no new code

Re-run `scripts/device/measure_firefox_mem.sh` on the tablet per the already-written M8 plan in
`docs/rust/reports/M8.md`; decide zram adoption from the real numbers, not a redesign.

### D. `app-catalogue-manager` device verification — device task, no new code

Run the existing, already-written section-2 checklist in
`openspec/changes/app-catalogue-manager/tasks.md` on the tablet (install/uninstall round-trip,
interrupted-install consistency, free-space refusal), then `openspec archive`.

### A. `app-nonroot-execution` — OpenSpec change (large, highest risk, staged)

Minimum viable first step, per the audit's own sizing: add one dedicated low-privilege user
(`apps`), drop **only Firefox** to it at launch (the one app parsing untrusted network input) via
a uid/gid change in `process.rs`, leave every other bundled app (terminal, files, code editor,
media apps) running as-is for now. Leave the control socket root-only `0600` as it is today — the
non-root `apps` user gets no direct socket access at all in this first step (Firefox doesn't need
IPC access anyway), which is the simplest safe posture and avoids inventing a permission tier
before there's a second consumer that needs one.

Proposal must state explicitly: what breaks if Firefox needs a capability it doesn't have as a
non-root user (e.g. a sysfs path it currently reads, a socket it currently writes) — audit
Firefox's actual current filesystem/device touches before assuming nothing breaks. Verify on the
tablet with the owner watching, with an explicit rollback path (previous release symlink), the
same way every risky change this session has been verified. Extending the same treatment to the
other bundled apps is a separate, later change, not part of this one.

---

## Part 3: Recommended order

1. B1 (wakeup gate) and C3 (build_rootfs fix) — trivial, zero risk, do first.
2. C1/C2 `display-frame-pacing`, step 1 only (instrumentation) — land and run on the tablet before
   anything else in that change.
3. D (`app-catalogue-manager` device verification) — exercises already-finished code, zero new
   code risk.
4. B3 (zram measurement) — a device measurement, not a change.
5. B2 (`app-cpu-priority`) — moderate, self-contained, no socket/privilege changes.
6. C1/C2 remainder (vsync probe, then wire-in only if supported).
7. A (`app-nonroot-execution`, Firefox-only) — last, most invasive, do it carefully with explicit
   approval at the staging step, same discipline as the rename-deployment incidents taught us.
