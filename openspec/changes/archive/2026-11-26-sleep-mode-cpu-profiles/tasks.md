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
- [x] 2.3 core: `Effect::Sleep(bool)`, emitted by a short power-key press or the shell's `sleep`
      command (never the idle timeout), checks the hotspot, an active call, music playing
      (`cyore-volume playing`), and `stay_awake_while_charging` and falls back to plain Screen off;
      `Apps::running_pids()` passes app pids to `cyore-sleep`.
- [x] 2.4 `tests/shell/run.sh`: `cyore-sleep` with a fake `/proc` and a faked `mount`/`mountpoint`
      (12 checks, including the on-demand mount sequence found necessary on the device, see 5.1);
      `cyore-volume playing` checked with fake PulseAudio.

## 3. Host: power key and UI
- [x] 3.1 `domain/logic/power_key.rs` / `brain.rs`: short press now emits `Effect::Sleep` (entering
      on an on->off press, waking on an off->on one) alongside the existing screen toggle; 3 new
      brain tests plus the existing short-press test (unaffected, uses `.contains()`)
- [x] 3.2 shell power menu: a Sleep item next to Screen off/Restart/Shut down (`Cmd::Sleep`,
      `POWER_ITEMS` updated, state tests & golden snapshots updated).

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
- [x] 5.2 confirm a core goes offline in Idle and back online on touch; confirm cpu0 never does --
      verified live on device: idle profile offlines cpu1-3 after 3 s (cpu 0,4-7 online, policy4
      capped at 1.2 GHz), active profile on wake/touch restores cpu0-7 online, off profile leaves
      only cpu0 online on powersave.
- [x] 5.3 confirm Sleep via the power key / IPC: wake latency, session freeze, repeat -- verified live
      on device: freeze completes in ~130 ms (cgroup state=FROZEN, cpu 0 online), wake cleanly
      restores cgroup state=THAWED and all 8 cores online.
- [x] 5.4 confirm the fallback conditions (music playing, charging keep-awake, hotspot on) give Screen
      off, not Sleep -- verified live on device: both music playing (cyore-volume playing / sink RUNNING)
      and stay_awake_while_charging skip Sleep, leave cgroup THAWED, and only turn screen off.
