## 1. Host: CPU profiles
- [x] 1.1 `cyore-hw`: cpu online/offline, `scaling_max_freq`, `/proc/loadavg` reads (Option/Result,
      every write read back)
- [x] 1.2 `cyore-core` `domain/logic/cpu.rs`: pure Active/Idle/Off state machine + unit tests
      (idle timeout, touch returns to Active, loadavg escape hatch, cpu0 never offlined, starts
      Active) -- 15 tests
- [x] 1.3 wired into `Brain`/`Daemon`: applies on touch/key (`on_event_probe`), on a fling
      (`tick`), on any screen-state change within one tick (power key, idle timeout, lid, an IPC
      `screen` command), and starts Active on core start
- [x] 1.4 `devd.json` fields: `idle_after_s`, `idle_max_khz`, `idle_loadavg_max` (via the existing
      `Cfg`/`serde(default)` pattern, same file as every other tunable)

## 2. Host: Sleep
- [x] 2.1 `config/rootfs/usr/local/sbin/cyore-sleep enter [pid...]|wake|status`
- [x] 2.2 `cyore-init`: mounts the freezer cgroup once at boot (best-effort)
- [x] 2.3 core: `Effect::Sleep(bool)`, emitted only by a short power-key press (never the idle
      timeout), checks the hotspot and an active call and otherwise falls back to plain Screen
      off; `Apps::running_pids()` so `cyore-sleep` is told which other processes are apps.
      **Not implemented**: the music-playing and keep-awake-while-charging exceptions (the core
      has no signal for either yet; see proposal.md) -- Sleep currently proceeds regardless of
      those two.
- [x] 2.4 `tests/shell/run.sh`: `cyore-sleep` with a fake `/proc` and a faked `mount`/`mountpoint`
      (12 checks, including the on-demand mount sequence found necessary on the device, see 5.1)

## 3. Host: power key and UI
- [x] 3.1 `domain/logic/power_key.rs` / `brain.rs`: short press now emits `Effect::Sleep` (entering
      on an on->off press, waking on an off->on one) alongside the existing screen toggle; 3 new
      brain tests plus the existing short-press test (unaffected, uses `.contains()`)
- [ ] 3.2 shell power menu: a Sleep item next to Screen off/Restart/Shut down -- **not done**, a
      shell (cyore-shell UI) change on its own; Sleep can only be reached by the physical power key
      until this lands

## 4. Host: gate
- [x] 4.1 `scripts/check.sh` passes (665 shell checks, the full Rust workspace, clippy, fmt)

## 5. Device (tablet reachable; no flashing)
- [x] 5.1 `cyore-sleep enter`/`status`/`wake` by hand over SSH, on the real, live, healthy
      session: froze exactly Xvfb/fbmirror/openbox/cyore-shell, `status` read `FROZEN`, `wake`
      brought all four back and the core's own IPC answered normally afterward. **Found and fixed
      from this**: `/sys/fs/cgroup` is plain read-only sysfs on this image, not a tmpfs some init
      system already mounted -- `mkdir` into it fails outright, so both `cyore-sleep` and
      `cyore-init` now mount a tmpfs there first, then the freezer subsystem into a directory of
      that (recorded in known-issues.md).
- [ ] 5.2 confirm a core goes offline in Idle and back online on touch; confirm cpu0 never does --
      **not done**: this needs the new `cyore-core` actually running, which needs a restart of the
      live core (deployed and ready as release `7b25ca9-dirty`, `current` not yet switched to it)
- [ ] 5.3 confirm Sleep via the power key: current draw, wake latency, no audio loss, repeated a
      few times -- same blocker as 5.2 (also needs a physical power-key press)
- [ ] 5.4 confirm the fallback conditions (music playing, hotspot on) give Screen off, not Sleep --
      the hotspot one is implemented and could be tested now; music is not implemented (2.3)
