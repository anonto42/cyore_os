# Sleep mode and CPU profiles

## Why

Owner request 2026-11-26 (docs/plans/52-power-drivers-display-cleanup.md, parts B and F): use
cores only when there is work, and a real Sleep mode (short press of the power key freezes
everything, one more press brings it straight back), on top of the existing Screen off. Device
facts confirmed live on the tablet tonight: two cpufreq policies, `policy0` = cpu0-3 (big, up to
2001 MHz) and `policy4` = cpu4-7 (little, up to 1500 MHz); taking a non-boot core offline and back
online works cleanly and MTK's PPM did not bring it back on its own over a 10 s test; the freezer
cgroup is not mounted by default but mounts and works correctly on demand.

## What changes

- **CPU profiles**, new pure logic in `cyore-core` (`domain/logic/cpu.rs`) plus small `cyore-hw`
  sysfs helpers (CPU online/offline, `scaling_max_freq`), every write read back to confirm it took:

  | Profile | When | Online | Governor |
  |---|---|---|---|
  | Active | screen on and touched/typed in the last 3 s, or a fling/animation is running | all 8 | schedutil, no cap |
  | Idle | screen on, no input for >= `idle_after_s` (devd.json, default 3) | cpu0 + the little cluster (cpu4-7) | schedutil, little cluster capped to `idle_max_khz` (default 1200000) |
  | Off | screen off, or sleep | cpu0 only | powersave |

  cpu0 (the boot CPU) is never taken offline, in any profile. Idle also reverts to Active if
  `/proc/loadavg`'s 1-minute figure rises above a small threshold (default 1.5), so a CPU-heavy
  task the owner is not actively touching (video playback with no hardware video decode path on
  this kernel, for one) is not left running on a capped, partly-offline CPU -- this was not in the
  original plan and is added because nothing in the core currently knows whether media is playing.
  On core start, the profile is always Active, so a crash can never leave the CPU capped.

- **Sleep (tier 1 only; tier 2 real suspend-to-RAM stays a separate, supervised experiment with the
  owner present, as the plan already said)**: a new script, `cyore-sleep enter|wake|status`, mounts
  the freezer cgroup on first use if it is not already mounted, puts the session's own process tree
  (Xvfb, fbmirror, openbox, cyore-shell and whatever it has launched) into it, and writes
  `FROZEN`/`THAWED`. The core calls it through the existing timeout-and-read-back pattern used for
  every other device script (`cyore-hotspot`, `cyore-audio`, ...), never blocking the main loop.
  Sleep forces the Off CPU profile and is skipped (falls back to plain Screen off) while music is
  playing, a call is active, the hotspot is on, or "keep awake while charging" is set -- exactly
  the exceptions in the plan.

- **Power key**: short press now means "toggle Sleep" (enter from on, wake from Sleep or Screen
  off) instead of the plain backlight toggle it is today; long press still opens the power menu,
  which gains a Sleep item alongside Screen off/Restart/Shut down. Screen-off's own idle timeout is
  unchanged; Sleep is not entered automatically by a timer in this change (only by the power key or
  the power menu) -- an automatic "go to Sleep after N idle minutes" is a small follow-up once the
  manual path is proven on the device.

## Out of scope

- Tier 2 (real `echo mem > /sys/power/state` suspend): separate change, owner present.
- cpusets routing background daemons (Wi-Fi/modem/GPS/logcap) to the little cluster: the plan's
  item 3; left for a follow-up once the profile switch itself is proven, to keep this change
  reviewable.
- An idle-minutes timer into Sleep automatically.
- Clean, ordered shutdown (stopping Wi-Fi/modem, SIGTERM before SIGKILL, remount read-only) for
  `poweroff` -- a different part of the plan (F1), not touched here.

## Device risk

CPU hotplug: every write goes through `cyore-hw`, is `Option`/`Result`, and is read back; cpu0 is
hard-excluded in code, not just by convention. If a write fails or disagrees on read-back, the
profile logic logs it and keeps going (worse power saving, never a stuck or unresponsive device).
Freezer: `cyore-sleep enter` only ever freezes processes it finds under the session's own cgroup,
never a blind freeze of the whole system; the core itself, dropbear, the Wi-Fi/modem daemons and
`cyore-sleep` are never inside it, so the power key, SSH and incoming calls keep working while
frozen. No partition is written and nothing is flashed.

## Secrets impact

None.

## Verification

Host: `domain/logic/cpu.rs` unit tests (profile transitions, the loadavg escape hatch, cpu0 never
offlined); `tests/shell/run.sh` covers `cyore-sleep` with a fake `/sys/fs/cgroup` and `/proc`.
Device (the tablet is reachable): enter Sleep from the power menu, confirm
`/sys/fs/cgroup/freezer/cyore-ui/freezer.state` reads `FROZEN`, current draw drops, SSH and a call
still work, one power press wakes it within about 500 ms with no audio loss; repeat several times
in a row; confirm the exceptions (playing music, a call) correctly fall back to plain Screen off.
