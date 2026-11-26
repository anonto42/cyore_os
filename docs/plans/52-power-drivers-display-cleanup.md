# 52: Power modes, hotplug drivers, CPU, audio, hotspot, 60 Hz display, repo cleanup

The owner asked for this on 2026-11-26. It is a plan only; no code has changed yet. Each feature
below becomes its own OpenSpec change before work starts (`rules/openspec-workflow.md`).

Device risk for every item: no partition is written and nothing is flashed. Everything ships over
SSH (`scripts/deploy.sh`, script copy). The only experiment that can hang the tablet is
suspend-to-RAM (Part 2, F2). It is gated: run by hand while the owner watches, with a reset path.

---

## Part 1: How the device works today (read this first)

```
 power on
    |
 boot_a ramdisk  (config/boot/init-os, FROZEN; stays PID 1 forever)
    |  mounts /dev /proc /sys, mdev hotplug helper, feeds the watchdog every 10 s,
    |  USB gadget (serial + network), mounts userdata (p44) on /newroot
    |  chroot /newroot /sbin/walpad-init
    v
 walpad-init  (config/rootfs-nopython/files/sbin/walpad-init  <- the image in use)
    |  1. clock, logs, devpts, safe-mode check (hold Vol-Down -> padui rescue UI)
    |  2. mount system/vendor/product from super (dmlinear), firmware binds
    |  3. dropbear (SSH)
    |  4. background: walpad-wifi (CONNSYS + wpa_supplicant), walpad-bluetooth, walpad-storage
    |  5. walpad-audio (codec mixer), background: walpad-sound (pulseaudio + parec|aplay bridge)
    |  6. walpad-supervise -> walpad-core      (Rust device daemon)
    |  7. loop: walpad-session -> Xvfb + fbmirror + openbox + walpad-shell
    v
 running system
```

**Three layers, one rule each:**

| Layer | What it is | Where | Rule |
|---|---|---|---|
| Drivers | Kernel 4.19 drivers, built-in or `insmod` of vendor `.ko` files. Shell scripts bring each one up. | `config/rootfs/usr/local/sbin/walpad-*` (wifi, bluetooth, gps, modem, audio, sound, storage, hotspot), `scripts/walpad-usbmode` | Scripts do the hardware work. Each one is idempotent, has timeouts, and has start, stop and status. |
| Core | `walpad-core`, one Rust daemon. It owns every piece of device state and serves IPC on `/run/walpad/control.sock`. | `crates/walpad-core` | The `domain/brain.rs` logic is pure: events go in, `Effect`s come out. `app/daemon/actions.rs` runs the effects (sysfs writes, running scripts). |
| Shell | `walpad-shell`, the touch UI. It is an X client and draws with tiny-skia. | `crates/walpad-shell`, `crates/walpad-ui` | It never touches hardware. It sends IPC commands to the core. |

**How work is scheduled ("tasks"):**
- There is no task scheduler of our own. The core runs one `poll()` loop with a deadline: 10 ms to
  1 s, 1 s when the screen is off. Its subsystems tick on intervals: battery every 10 s, status
  every 2 s, Wi-Fi, modem and others about every 2 s.
- The kernel scheduler places processes on the 8 cores. The `schedutil` cpufreq governor raises
  and lowers clock speed with load. When the screen goes off the core switches to `powersave`.
  Nothing switches cores off or pins tasks to cores.

**How hardware is detected:** everything is polled. Nothing listens for kernel uevents.
- `walpad-storage` checks the SD card and USB disks every 3 s.
- The core checks the headphone jack every 2 s and the charger every 10 s.
- The core lists USB devices every 2 s, but only to show notifications.
- The ZT9101 USB Wi-Fi dongle is manual (`walpad-usbmode up`).
- USB mice and keyboards are ignored.

**Display path, and why it is slow:**
```
 walpad-shell --PutImage (full frame, no shared memory)--> Xvfb 1280x1280 (file in /run)
   --> fbmirror polls (20 ms, then up to 32 ms of "settle"), compares the whole frame,
       rotates and copies 4 MB --> /dev/fb0 back page --> sysfs "pan" (no vsync)
```
Every frame is copied about four times in software. That is why the UI runs at roughly
12-25 fps; it has never been measured. The panel itself is declared 60 Hz in
`platforms/walton/walpad-8g/display.toml`, but that has not been measured either.

---

## Part 2: Requirements and plan

### A. Drivers turn on when hardware is plugged in and off when it is removed

**Today:** polled scripts with nothing tied together. There are also two bugs:
- The no-Python init never loads `mt6357-accdet.ko`, so jack detection is always "unknown".
- Plugging in a USB mouse or keyboard does nothing.

**Plan (OpenSpec change `hotplug-drivers`):**
1. **Uevent listener in walpad-core.**
   - Open a `NETLINK_KOBJECT_UEVENT` socket and add its fd to the existing `poll()` loop.
   - It works no matter which hotplug helper the ramdisk uses, so the frozen `init-os` is not touched.
   - New pure-logic module `domain/logic/hotplug.rs` turns `add`/`remove` events (subsystem,
     devpath, USB vid:pid, block name, input name) into `Effect::DriverUp(id)` and
     `Effect::DriverDown(id)`.
2. **Driver table in data, not code.** Add `platforms/walton/walpad-8g/drivers.toml`, one block per driver:
   match rule (subsystem plus vid:pid or name glob), up command, down command, grace delay.
   The core already loads `platforms/` profiles. Entries:

   | Hardware | On attach | On detach |
   |---|---|---|
   | SD card, USB disk | `walpad-storage mount <dev>` (turn the loop into a one-shot command; keep a slow 30 s poll as a safety net) | `walpad-storage unmount <dev>` |
   | ZT9101 dongle `2310:1a2b` | `walpad-usbmode up` | `walpad-usbmode down`, which runs `rmmod` after 5 s |
   | USB mouse or keyboard | core opens the evdev and injects input through XTEST, the same path touch uses | close the fd |
   | Headphone jack | load accdet at boot (bug fix); switch from the 2 s poll to evdev `SW_HEADPHONE_INSERT` events | route back to the speaker |
   | Charger | instant battery and charging refresh from the `power_supply` uevent | same |
3. **Never hot-unload** the built-in CONNSYS Wi-Fi, BT or GPS modules. known-issues: `rmmod` of
   CONNSYS causes watchdog resets. Those stay switch-driven, not hotplug-driven.
4. **Verify on the tablet:**
   - Plug and unplug an SD card, a USB stick, the ZT9101, and a USB mouse. Each should be
     handled within 1 s.
   - `/var/log/walpad-core.log` shows the matching `DriverUp` and `DriverDown` lines.
   - `lsmod` shows zt9101 gone after unplug.

### B. CPU: use cores only when there is work (battery)

**Facts:**
- The CPU is 8x Cortex-A53 in two clusters (2.3 GHz and 1.8 GHz).
- The kernel has `HOTPLUG_CPU`, `CPUSETS`, `UCLAMP_TASK` and `SCHED_TUNE`, plus the governors
  schedutil, powersave, conservative and performance.
- MTK PPM is built and exposes `/proc/ppm`. It may switch cores back on that we switch off;
  this has to be measured.
- Bugs:
  - The schedutil tuning lives only in the Python-image init.
  - It writes the global path, but this kernel uses per-policy paths
    (`policyN/schedutil/`), so it never took effect.
  - If the core crashes while the screen is off, the CPU stays on `powersave`.
  - `power.toml [governors]` is never read.

**Plan (OpenSpec change `cpu-power-policy`):**
1. **Measure first.** Add `scripts/device/measure_power.sh`. It logs `current_now`, per-core
   `online`, `scaling_cur_freq` and `/proc/ppm` state every second for 60 s. Run it in each state:
   idle home screen, scrolling, video, screen off. This gives a baseline in mA.
2. **New core module `features/device/cpu`** with three profiles:

   | Profile | When | Cores online | Governor |
   |---|---|---|---|
   | Active | touch or any animation in the last 3 s | all 8 | schedutil, fast ramp-up (per-policy `up_rate_limit_us`) |
   | Idle | screen on, no input for 3 s or more | 4 (little cluster) | schedutil, max frequency capped |
   | Off | screen off or sleep | 1-2 | powersave |

   - Moving between profiles is pure logic in `domain/logic/cpu.rs`, with unit tests.
   - Writes go through `walpad-hw` (`cpu/online`, `scaling_max_freq`, governor) and every write
     is read back to check it took.
   - Cores come back the moment a touch arrives (this happens in the input path, before rendering).
3. **Background work on the little cores.**
   - Create the cpusets `fg` (all cores) and `bg` (little cluster).
   - Put the Wi-Fi, modem and GPS vendor daemons, the logcap loop and package jobs in `bg`.
   - Put the shell, Xvfb, fbmirror and the foreground app in `fg`.
4. **Safety.**
   - On start the core always restores Active, so a crash cannot leave the CPU slow.
   - If PPM fights hotplug, fall back to frequency capping only.
   - Read the profile values from `power.toml`.
5. **Done when** screen-on idle current drops measurably from the baseline (target 20% or more)
   and touch-to-first-frame latency does not get worse.

### C. Hotspot must stay off unless the owner turns it on

**Facts:**
- The repo has no code that starts the hotspot at boot.
- There is no "hotspot enabled" flag.
- `/run` is wiped on every boot.

So whatever turns it on lives on the tablet, not in the source. The two leading suspects:
- the legacy `recovery-ap` service (hostapd, SSID "WalPad-Recovery"), which autostarts if old
  `/etc/walpad/services.d` or `/opt/walpad` files are still on userdata;
- the shell showing "on" only because an `ap0` interface exists.

**Plan (small fix, no OpenSpec needed unless the cause is new):**
1. **Diagnose on the tablet.** Use read-only commands with a timeout:
   - `ps | grep -E 'hostapd|dnsmasq|udhcpd'`
   - `ls /etc/walpad/services.d /opt/walpad`
   - `iw dev`
   - `walpad-hotspot status`
   - `grep -rl hostapd /etc /usr/local`
2. **Fix to match what we find:**
   - Delete the legacy service files from the device.
   - Make `walpad-hotspot status` report "on" only when hostapd is running, not merely when `ap0` exists.
   - Add a `/var/lib/walpad/hotspot-enabled` flag, written only by the UI switch.
   - At boot the core enforces it: if the flag is not 1 and an AP is up, it runs `walpad-hotspot stop`.
3. **Test:** a host shell test that boot with no flag means no AP; a device reboot shows no `ap0`
   and no hostapd.

### D. Sound is available after every boot

**Facts:**
- `walpad-audio` and `walpad-sound` start once at boot and nothing supervises them.
- If PulseAudio or the bridge dies, sound is gone until the next reboot.
- When the core starts it runs `walpad-audio jack speaker builtin`. That path skips the
  amp off/on "bounce" that commit 93730ab found is needed for the DAC to power on.
- `walpad-sound stop` uses `pkill -x aplay` across the whole system.

**Plan (OpenSpec change `audio-always-on`):**
1. Commit the pending `walpad-volume restart` work. It is already in the worktree and has tests.
2. Run `walpad-sound` under `walpad-supervise` so it restarts if it exits. Use pidfiles so `stop`
   kills only its own processes.
3. Give `walpad-audio jack ...` the same bounce as the boot path.
4. **Core audio watchdog**, part of the existing 10 s volume probe:
   - It runs when `pactl info` fails, or when the bridge pid has gone while the server answers.
   - It runs `walpad-volume restart`, at most 3 times a minute, and logs each run.
5. Re-assert the mixer when the screen wakes. It is cheap and covers any PMIC reset.
6. Add an IPC command `audio-restart` and a "Restart sound" button in Settings > Sound.
7. **Verify on the tablet:**
   - Sound plays after 5 cold boots and 5 reboots in a row.
   - `kill` of pulseaudio comes back within 15 s.

### E. Display: smooth, at least 60 Hz

**Honest limit:** with Xvfb, a software copy to fb0 and Firefox's software rendering, X apps
(browser, terminal, files) will not reach a steady 60 fps on these A53 cores. The shell's own
screens can (home, settings, quick settings, scrolling, animations). The plan targets 60 fps for
the shell and "as fast as possible" for X apps.

**Plan (OpenSpec change `display-60fps`), in steps; measure after each one:**
1. **Measure.**
   - Add a frames-presented-per-second counter to fbmirror, plus a frame-time log in the shell
     behind `WALPAD_FPS=1`.
   - Read the panel's real rate from vsync timing.
   - Fix `build_rootfs.sh` so fbmirror is always rebuilt. Today it is built only if missing,
     so the image may ship an old binary.
2. **Quick wins in fbmirror:**
   - The shell already pokes `/run/walpad/fbwake` after each finished present. Skip the 8-32 ms
     settle in that case.
   - Have the shell write the damaged rectangle into the FIFO, so fbmirror compares and copies
     only those rows.
   - Present with the `FBIOPAN_DISPLAY` ioctl instead of a sysfs write. Use
     `FBIO_WAITFORVSYNC` if the MTK fb supports it, so tearing stops.
3. **Quick wins in the shell:**
   - Add damage tracking for the main window, so it redraws and sends only what changed.
   - Cache static layers (wallpaper, top bar) between frames.
   - Run fling and animation ticks on a 16 ms clock tied to the present.
4. **Direct path (larger, optional; decide after steps 1-3):**
   - When a shell screen is in front, the shell draws straight into the fb0 back page and pans it.
     That removes Xvfb, fbmirror and two copies.
   - X apps keep the Xvfb and fbmirror path.
   - A display "owner" switch in the core gives fb0 to one writer at a time.
5. **Never write fb0 `blank 4`.** It resets the audio codec (known-issues).
6. **Done when** scrolling in Settings and the launcher holds 55-60 fps, measured by the
   counter, with no tearing in a slow-motion phone video.

### F. Three power modes: Power off, Screen off, Sleep

| Mode | What happens | How to enter | How to wake |
|---|---|---|---|
| **Power off** | Full shutdown | Power menu > Shut down (two taps) | Power key (boot) |
| **Screen off** | Backlight off, CPU on powersave, shell and fbmirror paused. Music, downloads, hotspot and calls keep running. | Screen-off timeout, or Power menu > Screen off | Power key, or a touch |
| **Sleep** | Screen off, plus every app and the UI frozen. Only the core watches the power key, the modem (calls) and alarms. | **One short press of the power key** | One short press of the power key |

**F1. Power off.** It exists, but it is a hard `poweroff -f`. Make it clean:
- stop the modem and Wi-Fi;
- send SIGTERM to apps, wait 3 s, then SIGKILL;
- `sync`, then remount userdata read-only;
- then `poweroff -f`.

All of this runs in `app/daemon/system.rs::halt`, with a 10 s total timeout so it can never hang.

**F2. Sleep. Built in two tiers; tier 1 is enough to ship.**
- **Tier 1, process freeze (safe, works on this kernel):**
  - Kernel support: `CGROUP_FREEZER=y`.
  - At boot, mount the freezer cgroup. Put the session (Xvfb, fbmirror, openbox, walpad-shell)
    and every launched app into `freezer/walpad-ui`.
  - Sleep means:
    1. Turn the backlight off.
    2. Write `FROZEN`.
    3. Switch cores to the CPU "Off" profile (B).
    4. Stretch the core loop's intervals: status every 30 s, Wi-Fi and modem checks every 60 s.
  - Wake means:
    1. Write `THAWED`.
    2. Switch to the CPU "Active" profile.
    3. Turn the backlight on.
    4. Force a full repaint.
  - Every step has a timeout. The core itself is never frozen, so the power key always works.
  - Exceptions, where sleep falls back to Screen off:
    - music is playing;
    - a call is active;
    - the hotspot is on;
    - "keep awake while charging" is set.
- **Tier 2, real suspend-to-RAM (`echo mem > /sys/power/state`):**
  - Battery saving is much bigger.
  - It is untested: vendor Wi-Fi and modem may hang, and the ramdisk watchdog is only fed while
    the CPU is running.
  - A supervised experiment first, with the owner present:
    1. Set an RTC `wakealarm` 20 s ahead as a guard.
    2. Suspend.
    3. Check that SSH, Wi-Fi, modem and audio come back.
    4. Repeat 20 times.
  - The recovery path is the 15 s power-key hold.
  - Turn it on only if all 20 passes succeed, behind a Settings switch.

**F3. Power key mapping (owner decides; recommendation):**
- short press: Sleep, or wake from Sleep or Screen off;
- long press (1 s): the power menu, with Sleep, Screen off, Restart and Shut down;
- the screen-off timeout gives Screen off, and Sleep follows after 5 more minutes idle.

**F4. Verify on the tablet:**
- In Sleep, `cat /sys/fs/cgroup/freezer/walpad-ui/freezer.state` shows `FROZEN`.
- `current_now` falls below the Screen-off figure.
- One press brings the UI back within 500 ms, with no audio loss.
- 50 sleep/wake cycles in a row pass.

---

## Part 3: Make the repo easy to read

**What makes it hard today**, from the 2026-11-26 audit:
- **Two root-fs trees.** `config/rootfs` holds the Python image. `config/rootfs-nopython` holds
  the image actually in use and copies over the first. The two `walpad-init` files have drifted
  apart: accdet and CPU tuning exist only in the unused one.
- **`scripts/` has 82 files in one flat folder.** About half are legacy (VPS, IchiBazar,
  serial-era Python, the old SD Wi-Fi flow). Six reference nothing. Dangerous flash scripts sit
  next to harmless ones.
- **OpenSpec was moved by accident** into `graphify-out/openspec/` (commit 89e13d0). The
  `openspec` CLI and the rules expect `./openspec/`.
- **The README and Makefile describe the August VPS era.** No Makefile target exists for check,
  build or deploy. About 12 doc links point at `docs/99-status-log.md`, which has moved.
- **Legacy config folders are still present:** `config/services`, `config/compose`,
  `config/podman`, and `boot/init-ui`.
- **About 47 MB of graphify snapshots are tracked in git.**
- **`hwparam.json` is tracked in git.** It holds this tablet's MEID, SoC ID and CID; the project
  rules say device IDs stay local.
- **The crates use many tiny files** (core 169, shell 220) and have no map of where things are.

**Target layout:**
```
walpad.8g/
  README.md          what it is, 1-page architecture, folder map, the 5 commands you need
  Makefile           make check | rust | image | deploy | flash-help (flash itself stays manual)
  crates/            Rust (each crate gets a README with a module map)
  config/
    boot/            FROZEN ramdisk (init-os only stays active)
    rootfs/          THE image overlay (merged; no Python)
  platforms/         device profiles (+ drivers.toml)
  tools/             our C tools: fbmirror, padui, dmlinear, camacdk, propshim(32)
  third_party/       kernel-mt6765-4.19 (submodule), mtk (mtkclient, ignored)
  scripts/
    check.sh         the commit gate (stays here)
    build/           build_rootfs, build_rust, rust.sh, ci/, modules/ (bt, wifi, zt9101, codec)
    device/          deploy, wifi_find, on-tablet checks and measurements
    flash/           DANGER: flash_os, flash_partition, fastboot_py, boot_kernel, instant_catch + README
    host/            udev rules, recon still in use
  tests/
  docs/
    ARCHITECTURE.md  Part 1 of this file, kept current
    rust/  plans/  learn/
  openspec/          moved back from graphify-out/
  data/              reference dumps (recon, kernel config) + firmware inputs
```
Everything legacy is deleted. Git history keeps it, and `docs/legacy.md` lists what was removed
and the last commit that had it.

**Phases.** Each phase is one commit, `scripts/check.sh` must pass, and the device is never touched.
0. **Safety and broken paths:**
   - `git mv graphify-out/openspec openspec`.
   - Untrack `hwparam.json` and add it to `.gitignore`. History still holds it; rewriting history
     needs a force-push, which the rules forbid unless the owner decides.
   - Fix the stale `docs/99-status-log.md` links.
   - Stop tracking the dated graphify snapshots.
1. **One image:**
   - Merge `rootfs-nopython` into `rootfs`, with one `walpad-init` that includes accdet.
   - Delete the Python files and the Python tests.
   - `build_rootfs.sh` builds the Rust image by default; drop `WALPAD_NO_PYTHON`.
   - Move `scripts/walpad-usbmode` into `config/rootfs/usr/local/sbin`.
2. **Remove legacy:**
   - the VPS, docker and services scripts;
   - the serial-era Python;
   - the old SD Wi-Fi flow, except the frozen `mtk_stack_up.sh`;
   - `config/services`, `compose` and `podman`;
   - the orphans;
   - `images/` and `tools/image-builder` (scaffolds nothing reads);
   - the Makefile's legacy targets and the Python-only `flake.nix` parts.
3. **Sort `scripts/` into `build/`, `device/`, `flash/` and `host/`:**
   - Fix the `cd "$(dirname "$0")/.."` roots and every path listed in the audit (check.sh,
     tests, Rust test fixtures, agent rules and scopes).
   - Move the kernel submodule and mtkclient to `third_party/`, and update `.gitmodules`, KSRC
     defaults and `.gitignore`.
   - **Ask the owner** before moving any frozen path (`scripts/mtk_stack_up.sh`,
     `tools/propshim`); by default they stay where they are.
4. **Docs:**
   - New README and `docs/ARCHITECTURE.md`.
   - One README per top-level folder and per crate ("where to change X").
   - Fix the duplicate 45- plan number.
   - Update `.agents/shared` rules and scopes, CLAUDE.md and AGENTS.md to the new paths.
5. **Do not do another big re-split of the crates.** The hexagonal refactor is 12 days old. Crate
   READMEs fix most of the confusion at lower risk.

---

## Order of work (recommended)

1. Cleanup phases 0-1. They are mechanical, and phase 1 fixes the init drift that breaks the
   jack and the CPU tuning.
2. C (hotspot): diagnose and fix. D (audio always on).
3. F (power modes, tier 1 Sleep) and B (CPU profiles). These share the Off profile.
4. A (hotplug drivers).
5. E (display 60 fps), steps 1-3, then decide on step 4.
6. Cleanup phases 2-4 (once the features stop moving files around). F2 tier 2 (suspend)
   experiment, with the owner present.

## Open questions for the owner
1. Should a short press of the power key mean **Sleep** (recommended) or **Screen off**?
2. Should the hotspot always start **off** after a reboot (recommended), or come back if it was on?
3. Legacy files: **delete** (recommended; git keeps the history) or move to an `archive/` folder?
4. `hwparam.json`: **untrack only** (recommended), or also rewrite history and force-push?
