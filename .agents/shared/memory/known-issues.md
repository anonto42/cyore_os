# Known Issues and Traps

- `pkill -f <pattern>` over SSH also matches the SSH shell's own command line and kills the
  session: use `pidof`, or anchored `pgrep -f "^/path"`.
- busybox `blkid` ignores `-o value -s TYPE`: parse `TYPE="..."` from the full line.
- busybox has no `xxd`; the tablet has no `scp`/sftp: copy with `ssh host 'cat > f' < f`
  (`scripts/deploy.sh` does this and verifies hashes and the live files).
- `speaker-test`/raw `hw:0,0` at 48 kHz or default buffers hangs the tablet (hardware watchdog
  reboots it after minutes, sometimes not at all: then hold power 15 s).
- Sound (owner request 2026-11-10): Firefox/apps play through a system-wide PulseAudio (`cyore-sound`,
  `/etc/pulse/*`, socket /run/pulse/native) whose only sink is `hw:0,0` at 44.1 kHz (system.pa).
  Never add `pulseaudio-alsa`/`alsa-plugins-pulse` (they redirect ALSA `default` into pulse: a loop). Volume is
  software (`cyore-volume`, owned by cyore-core); the codec PGA gain is only the no-pulse fallback. Idle pulse
  suspends the card after 10 s, so `aplay`/`cyore-volume test` still work then.
- Kernel threads have the boot ramdisk as root (chroot boot): firmware for request_firmware must be
  bind-mounted under `/proc/2/root` (done in cyore-init).
- `/dev` is a bind of the ramdisk's: `/dev/pts` must be mounted in the chroot (cyore-init).
- Zombies of an earlier core are reparented to the ramdisk PID 1, which never reaps: process
  checks must skip state Z.
- openbox ignores the position of managed dock-type windows: strips (dock, keyboard, mouse pad)
  are override-redirect plus a managed 1x1 strut window.
- matchbox-keyboard is maximised by openbox and loops at ~85% CPU: replaced by the shell keyboard.
- Vendor daemons must run under their own process name (symlink to the bionic linker named like
  the daemon): the ccci driver rejects MD start from a process called `linker`.
- Modem/GPS daemons are 32-bit: 32-bit linker, `/vendor/lib`, VNDK APEX libs (mounted from
  `/system/system/apex/com.android.vndk.current.apex`), `libwpdprops32.so`.
- mtkclient: after a dump the preloader session can stay open; a flash may then fail at once with
  "Wrong magic" (nothing written); replug and retry.
- Agent worktrees may start from an old base commit (058bbe4): tell agents to check
  `git log -1` and `git reset --hard main` in their own worktree. Agents hit the 5-hour usage
  limit and must be resumed with SendMessage.
- Never register binfmt_misc entries from a privileged container: the registry is host-global
  (a bad entry broke every exec on the PC until reboot).
- `/tmp/wpd-props` is the Wi-Fi stack's property file and the (frozen) 64-bit shim reads only its
  first 8 KB. Never append build.prop lines to it: the chip id behind them is invisible, wmt_launcher
  never serves, no Wi-Fi/Bluetooth. Modem/GPS use `/tmp/wpd-props32`, the camera `/tmp/wpd-props64`.
  Opening `/dev/stpbt` (Bluetooth) before wmt_launcher serves also wedges CONNSYS: Bluetooth starts
  only once `wlan0` exists (cyore-init).
- Never extract a tar built on the PC onto the tablet as root without `--no-same-owner`/ownership
  forced: PC uid 1000 owned `/` and `/root`, dropbear then refused the key (no SSH). Recovery that
  worked: read-only mtk dump, fix inodes on a copy with debugfs, `jr` replay, write back only the
  changed blocks, read back and compare (owner approved each write).
- The USB serial console `/dev/ttyACM0` (after boot) is a root shell of the ramdisk; the system is
  under `/newroot`. `build/tools/ser.py 'cmd'` (run with tools/mtk/.venv/bin/python) sends one
  command. Use it when Wi-Fi is down.
- `find / -user 1000 -exec chown` also hits the NV partition roots (nvdata 0:1000, nvcfg/protect_f/
  protect_s 1000:1000): exclude `/mnt/vendor` (restored from the backups once).
- `LK Load MD: Disabled` (`cat /sys/kernel/ccci/lk_md`): the bootloader did not load the modem this
  boot (seen after a restart via the flash tool); no software can start it, reboot normally.
- zsh does not word-split unquoted variables: use arrays or sh -c.
- Mobile data link (static RE 2026-11-11, `docs/plans/42-mobile-data-link.md`): the interface for `+EIF: <id>, ifup` is `ccmni<id%100>` (302 = ccmni2, not ccmni0) and the RIL confirms it with `AT+EIF=<id>, "ifst", "up", <type>` (quotes and spaces exactly) on `/dev/radio/pttynwcmd`. Device-verified result pending: if downlink still fails see the experiment list there.
- No sound (YouTube silent, 2026-11-11): `period_time`/`buffer_time` inside a plug `slave {}` make alsa-lib
  fail with "Unknown field period_time", so PulseAudio's sink never loaded (log: "Failed to parse module
  arguments", `mixer_reset` is no alsa-sink argument either) and Firefox had no output. dmix fails too (no
  SysV IPC). Fix: sink on `device=hw:0,0` with rate/format/fragments in system.pa; plain plug in asound.conf.
- Audio lost after fb0 blank / screen off (2026-11-15): writing `4` to `/sys/class/graphics/fb0/blank`
  triggers PMIC analog power-down, which resets the MT6357 audio codec and turns off all mixer switches.
  Never blank fb0 for power saving. Also, Cyore speaker routing requires BOTH `Speaker_Amp_Switch On`
  (enables internal DAC power) AND `Ext_Speaker_Amp_Switch On` (AW87519 external amplifier). The `parec | aplay`
  bridge latency must be >=100ms with buffer >=8192 frames; 20ms starved `aplay` during high-CPU video playback.
- Panel colours (2026-11-11): /dev/fb0 reads a pixel's bytes as R,G,B (not B,G,R): solid red written as BGRA
  showed blue, blue showed red, YouTube's red logo looked purple. fbmirror swaps the R/B bytes (PX macro).
  Anything else drawing straight to fb0 (padui, splash) needs the same order. Test: write solid colours to
  /dev/fb0 with fbmirror stopped and pan "0,0".
- USB driver-CD dongles (2026-11-11): once `usb-storage` binds the fake CD, SCSI scan, `eject`, `dd` and
  `usb_modeswitch` all hang; only a udev-at-plug-in switch works reliably. A passthrough of it at VM boot hangs
  Windows Setup. Details: `memory/usb-dongle-identify.md`.
- QEMU user-net DNS (slirp) uses only the FIRST `/etc/resolv.conf` nameserver. Here that is the host's own LAN IP with
  nothing listening, so the guest has a link but no DNS: set the guest DNS to 8.8.8.8 (and `ipv6=off`).
- QEMU monitor over `nc -U`: `nc` never exits (wrap in `timeout`); `sendkey` uses the GUEST layout (UK: `|` is
  `shift-less`, `*` is `shift-8`). Never `pkill -f <pattern>` from a shell whose own command line contains it.
- `rtl8xxxu` has no `new_id` (no runtime ID adding): a clone ID needs a rebuilt module. One constant value for all
  register reads means the chip is not Realtek.
- ZT9101 driver in monitor mode (2026-11-12): receive needs the RCR filter command (`UMSG_OPS_MP_SET_PRX`), not just
  `iw set type monitor`; radiotap must not claim an FCS the chip does not append; `iw dev info` shows no channel
  (no get_channel op, cosmetic). Details and patch: `memory/usb-dongle-identify.md`.
- Wi-Fi monitor mode (2026-11-12): wlan_drv_gen4m has it in source (CFG_SUPPORT_SNIFFER_RADIOTAP,
  gated off in the stock build); scripts/build_wifi_module.sh builds a working replacement (confirmed:
  matching vermagic/CRCs, monitor-mode functions present, loads cleanly). Two ways to actually run it
  were tried and both are dead ends:
  - Boot-time preload (insmod before wmt_drv/wmt_chrdev_wifi exist): safe, but wlan_drv_gen4m needs
    those two loaded first; cyore-wifi's own insmod_once calls for them run back-to-back with no
    usable gap to win the race from a separate script without touching CONNSYS (forbidden).
  - Live hot-swap on an already-running chip (even with the correct `echo 0`/`echo 1` to /dev/wmtWifi
    power-off/on, mtk_wcn_wmt_func_off/on): watchdog-reset the tablet (self-recovered, no lasting
    damage both times, but not safe to repeat).
  - The only way left is replacing /vendor/lib/modules/wlan_drv_gen4m.ko itself, so the stock boot
    sequence (already correct) loads it unmodified. /vendor is dm-verity protected: a plain
    `mount -o remount,rw` is refused ("Permission denied") even as root. Doing this for real needs
    disabling Android verified boot (vbmeta), which is actual partition flashing (mtk.py/fastboot) and
    carries real brick risk (not self-recovering like the above) - owner decided not to pursue this.
  Conclusion: monitor mode is not usable on this tablet's current boot chain. Don't re-attempt the
  boot-race or live-swap approaches; they're confirmed dead ends. Revisit only if the owner explicitly
  wants to disable verified boot.
- ZT9101 USB Wi-Fi dongle on Cyore itself (2026-11-12, `openspec/changes/zt9101-usb-wifi-driver/`):
  station mode, monitor mode AND injection all confirmed working via a custom-built
  `zt9101_ztopmac_usb.ko` (`scripts/build_zt9101_module.sh`) -- unlike the onboard CONNSYS chip above,
  this one is NOT a dead end. Traps hit along the way, reusable for any future out-of-tree USB driver
  build on this kernel:
  - Building an out-of-tree module whose source lives outside the kernel tree (`M=<external path>`)
    still needs `Module.symvers` written at the kernel BUILD tree's root ($S in `build_bt_module.sh`'s
    scheme), never in the module's own directory -- modpost looks there regardless of where `M` points;
    writing it to the module dir silently produces a CRC-less, unverified `.ko`.
  - A driver with its own platform-select Makefile (`HOST_PLAT`) that doesn't list this device needs
    `HOST_PLAT` set to anything unmatched to skip those branches and pass ARCH/CROSS_COMPILE/KSRC on
    the command line instead -- but check what else those branches set besides the toolchain
    (`-DCONFIG_LITTLE_ENDIAN` here) and pass it back via `USER_EXTRA_CFLAGS`/`EXTRA_CFLAGS`, or code
    guarded on it silently breaks (here: a union's only member, used by TKIP/AES IV macros).
  - `LLVM=1` must be passed explicitly to an external module's OWN inner `$(MAKE) -C $(KSRC)
    M=$(WDRV_DIR)` invocation too, not just the outer one -- it is not automatically forwarded by every
    out-of-tree Makefile the way ARCH/CROSS_COMPILE are.
  - A genksyms-computed CRC can legitimately disagree with a real vendor module's CRC for a symbol
    exported from a MTK-vendor-patched kernel file (`kernel/sched/core.c`, `mm/memory.c` here) when the
    only kernel source tree available (`tools/kernel-mt6765-4.19`) is a different point-release than
    what actually built the running kernel -- the header overlay fixes `include/`, not `kernel/sched/`
    or `mm/`. Vendor's CRC (read from an already-loaded module) is ground truth in that case; trust it
    explicitly and narrowly (see `scripts/bt/merge_symvers.py`'s optional expected-mismatch arg), don't
    loosen the check generally.
  - This chip ships in a fake-CD-ROM mode (`2310:1a2b`) until mode-switched to Wi-Fi mode (`2310:9086`);
    on Cyore, `usb-storage` auto-binds the fake CD on enumeration same as on a PC (same trap as "USB
    driver-CD dongles" above) -- unbind it (`echo IFACE > /sys/bus/usb/drivers/usb-storage/unbind`)
    BEFORE running `usb_modeswitch`, or the switch can hang. The host PC's own known-good
    `/etc/usb_modeswitch.d/2310:1a2b` config (`StandardEject=1`) works unchanged on Cyore.
  - The dongle showed real USB enumeration instability directly on the bare OTG port (repeated
    connect/reset/disconnect within ~200ms, several times) before ever settling -- looked like a
    power-delivery limit, not a software bug. It did eventually enumerate and stay stable on retries
    without a powered hub in the end, but that is the first thing to suspect if it recurs.
  - Running the dongle in STATION mode (own DHCP lease) at the same time as the onboard Wi-Fi's own
    station-mode connection broke the tablet's SSH/network reachability for several minutes
    (`Destination Host Unreachable` from the LAN gateway) -- the tablet itself never crashed (uptime
    never reset, screen stayed responsive) and it self-recovered (a later DHCP lease landed on a
    different address), but avoid two simultaneous station-mode radios on this tablet until the actual
    routing conflict is root-caused. Monitor mode does not carry this specific risk (no DHCP).
  - `ifname=`/`if2name=` in this driver's config file MUST be set to something other than
    `wlan0`/`p2p0` -- those names are already owned by the onboard CONNSYS chip, which stays up the
    whole time; this driver defaults to `wlan0` in its sample config and would collide.
  - For any aircrack-ng-suite work on this device, install `aircrack-ng` inside the already-provisioned
    `cyore-kali` chroot (`openspec/changes/kali-chroot-mode/`, `/usr/local/sbin/cyore-kali mount` then
    `run`), not via `apk add` into the base Alpine rootfs -- the chroot shares the host kernel so it
    sees the dongle's netdev directly, and this keeps the security-testing tool stack out of the base
    image.
- Headphone impedance always reads 0 (2026-11-13, `openspec/changes/headphone-impedance-muffled-audio/`):
  do NOT assume `set_hp_impedance_ctl` is NULL just because `Audio HP ImpeDance Setting` (numid 20)
  reads 0 -- in `mtk-soc-codec-6357.c`, registration (`init_afe_ops`/`set_codec_ops` in
  `mt6765-sound.c`) is unconditional and matches this board's `r1_defconfig` exactly. The real cause:
  `cyore-audio` turns `Audio_Amp_L_Switch`/`Audio_Amp_R_Switch` On at boot and never back off, which
  keeps `mAudio_Ana_DevicePower[HEADSETL/R]` (so `GetDLStatus()`) permanently true, which trips
  `OpenHeadPhoneImpedanceSetting()`'s very first guard (`if (GetDLStatus()) return false;`) on every
  read, so `detect_impedance()` never runs. `hp_impedance` also has zero downstream consumers in this
  driver -- fixing the readback alone changes nothing audible. `Apply_N12DB_Gain` (numid 22, a real
  `-12dB` de-gain on the headset IVBUF path inside `Headset_Speaker_Amp_Change()`) is the one real,
  wired, currently-Off-by-default gain-compensation knob that actually affects headphone playback;
  worth trying by ear (bounce `Headset_Speaker_Amp_Switch` after setting it, see the OpenSpec
  proposal) before any kernel work on this path.
- Compile-checking one in-tree (obj-y) kernel source file with `make path/to/file.o` does NOT pick up
  the parent directory's `subdir-ccflags-y` (e.g. `sound/soc/mediatek/Makefile`'s `-I.../common_int`,
  `-I.../codec/$(MTK_CODEC)`) the way a full `make modules`/`make vmlinux` build would -- pass the
  same `-I` paths explicitly via `KCFLAGS` (see `scripts/build_codec_check.sh`). Also: Debian's
  packaged clang-11.0.1-2 splits function-pointer-signature mismatches into
  `-Wincompatible-function-pointer-types`, separate from `-Wincompatible-pointer-types` (which this
  kernel tree already disables treewide) -- the real vendor clang-11.0.1 r383902 toolchain does not
  make this split, so a pre-existing, harmless `int`-vs-`void` `.remove` mismatch (present identically
  in both `mt6357` and `mt6358` codec drivers) only errors under the stand-in toolchain; suppress it
  in the build script's flags, don't "fix" source that builds fine on the real toolchain.
- Process groups in scripts (2026-11-26): `kill -TERM -- -PGID` is rejected by both dash ("Illegal
  number") and busybox ash ("invalid number '--'"); write `kill -TERM "-$PGID"`. A wrong form silently
  kills only the loop and leaves parec/aplay running.
- Host X tests (2026-11-26): killed test runs leave `/tmp/.X<n>-lock` files of dead Xvfb servers; a later
  Xvfb on that display refuses to start, so cyore-core/cyore-shell X tests fail with "Connection
  refused"/"Permission denied" only in full runs. Delete locks whose pid is dead, then rerun.
- Hotspot state (2026-11-26): `cyore-hotspot status` only knows APs it started (state file in /run),
  so an access point started by anything else is invisible to cyore-core; `cyore-hotspot guard`
  (run by cyore-init) finds hostapd via /proc instead.
- Device-wide `cp -a` locks out SSH (2026-11-26): `scripts/device/upgrade_to_cyore.sh` ran
  `cp -a $S/. /` on the tablet, where `$S` was a local git checkout packaged on the dev host. Git
  tracks a file's executable bit but never a directory's mode, so `config/rootfs/root` on this host
  was a plain 775 (group/world-writable) directory from checkout. `cp -a` carried that mode onto the
  live `/root`, and dropbear then refused every pubkey login (it checks the home directory is not
  writable by anyone else) — SSH access was lost with no code bug on the device itself. Fixed by
  copying file-by-file (`mkdir -p` + `cp` + `chmod`, matching each file's own mode; `mkdir -p` never
  touches a directory that already exists) instead of a directory-wide `cp -a`/`tar -x` over a live
  system, and by reasserting `chmod 700 /root` and `/root/.ssh` defensively either way.
  Recovery used here: the tablet's own on-screen Terminal app runs as root (HOME=/root, no SSH
  needed) — `chmod 700 /root; chmod 700 /root/.ssh; chmod 600 /root/.ssh/authorized_keys` from there
  restores pubkey login at once. The ramdisk's telnet-over-USB (192.168.42.1, scripts/console.py)
  works even if the touchscreen session itself is unusable.
- Rename and a stale `runtime.conf` (2026-11-26): `upgrade_to_cyore.sh` moved `/etc/walpad` to
  `/etc/cyore` (correct), then preserved every existing file there over the shipped defaults
  (meant to protect the owner's own settings). But `runtime.conf`'s own field names changed as
  part of the rename (`WALPAD_DEVICE` -> `CYORE_DEVICE`), so the kept-old file made the new
  `cyore-rust-check` see no value at all for `CYORE_DEVICE`, decide the device was unusable, and
  fall back to the ramdisk's padui rescue screen. The image's own shipped config files
  (apps.json, catalogue.json, defaults.json, devd.json, keys.json, openbox-rc.xml, runtime.conf,
  touch.json) are never owner data (owner data such as hotspot.conf is never part of the image in
  the first place), so the script now always overwrites them with the current version instead of
  preserving an old copy across a rename.
  Once the ramdisk's own 150 s padui fallback has triggered, it keeps restarting padui in a loop
  for the rest of that boot no matter what is fixed inside the chroot (config/boot/init-os
  `start_padui`'s `while true` loop; there is no code path to cancel it short of a reboot) --
  fixing the cause only pays off on the *next* boot.
- Freezer cgroup must never freeze Xvfb, fbmirror, openbox, or cyore-shell (2026-11-26):
  Freezing Xvfb causes cyore-core (an active X11 client that queries focus, windows, and ping) to
  deadlock synchronously in `unix_wait_for_peer` waiting for an X reply that never comes, wedging the
  main event loop and making the power key completely unresponsive. Freezing fbmirror (/dev/fb0)
  causes uninterruptible D-state driver locks against MediaTek fb0. The session daemons already idle
  at 0.0% CPU when the backlight is off and fbmirror pauses on `screen: off`; `cyore-sleep` therefore
  only freezes user-launched app trees passed via arguments, keeping the display stack live.
- Freezer cgroup needs its own tmpfs first (2026-11-26): `/sys/fs/cgroup` on this image is plain
  read-only sysfs, not a tmpfs some init system already mounted -- `mkdir` into it fails outright
  ("No such file or directory"). Mount `mount -t tmpfs tmpfs /sys/fs/cgroup` first, then
  `mount -t cgroup -o freezer none /sys/fs/cgroup/freezer`; the freezer mount alone is not enough.
  Confirmed on the device: with the tmpfs step, the freezer cgroup mounts and freezing/thawing the
  session (Xvfb, fbmirror, openbox, cyore-shell) works cleanly and the core's own IPC keeps
  answering throughout (cyore-core, dropbear and every vendor daemon are never frozen).
- MediaTek MT6765 baseline load average is ~11.2 (2026-11-26): 11 kernel threads (`ddp_irq_log_kth`,
  `decouple_trigge`, `amms_task`, `hang_detect`, `ccci_fsm1`, `ccci_poll1`, `gauge_coulomb_t`,
  `battery_thread`, `power_misc_thre`, `ipi_cpu_dvfs_rt`, `charger_thread`) stay permanently in
  uninterruptible sleep (D state) waiting on hardware events. In Linux, D-state tasks count directly
  towards `/proc/loadavg`, so the 1-minute load average on this kernel never falls below 11.0 even when
  idle. CPU profile logic's `idle_loadavg_max` must therefore use a threshold above 11 (default 14.0,
  i.e. baseline + 3.0 of real CPU work), otherwise the system will never enter the Idle profile.
- Shell interpolation of IPC/kernel data (2026-11-26, code review): two spots built a command with
  `sh -c "timeout Ns prog $arg"` from data that was not (storage_mount/unmount's IPC `dev`) or only
  loosely (drivers.toml `up`/`down` templates filled with a kernel uevent's DEVNAME) validated.
  Fixed by execing `timeout` directly with an argv array instead of a shell string in both places;
  storage_mount/unmount's `dev` is also now validated (1-32 ASCII alphanumeric). Any future
  Command::new("sh").arg("-c", ...) built from IPC or device/kernel-sourced text is the same bug.
- cyore-shell lib tests share a process-wide theme global (2026-11-26): several tests
  (`features::mobile::tests::lines_for_every_state`, `features::mousepad::tests`,
  `features::phone::phone_ui::tests`) read color constants that depend on `theme()`'s current
  value; when `cargo test -p cyore-shell --lib` runs as part of the full workspace matrix
  alongside other crates (as `scripts/check.sh` does), parallel test threads can read the wrong
  theme mid-test and fail with a color mismatch. All 286 pass cleanly with
  `cargo test -p cyore-shell --lib` run alone. Treat a color-mismatch failure in these modules as
  this flake before assuming a regression; rerun in isolation to confirm.
- `Audio_Amp_L/R_Switch` silenced the speaker on every boot/restart (2026-11-26, owner report
  "sound issue was not solved"): these two ALSA controls are the MT6357 codec's master
  playback-enable, confirmed against the vendor driver source
  (`tools/kernel-mt6765-4.19/.../mtk-soc-codec-6357.c`, a comment there documents
  `GetDLStatus()` reading them as the DAC-active flag) and against a prior, unrelated
  investigation (`openspec/changes/headphone-impedance-muffled-audio`) that explicitly relied on
  "boot default: speaker amps on (unchanged behaviour)" as an invariant. `cyore-audio`'s `jack
  speaker` case (added later, for the headphone-mic-jack feature) set them `Off` and never back
  `On` -- an incomplete copy of the neighbouring "Off then On to force a transition" pattern used
  for `Speaker_Amp_Switch`/`Ext_Speaker_Amp_Switch`. Every `cyore-core` start applies this route
  at startup whenever no headphones are plugged in (`jack.rs`'s initial `pending = true`), so this
  fired on every boot and every manual core restart -- all the software-side signals (PulseAudio
  sink state, volume, `paplay` exit code) looked completely healthy throughout, because the break
  was downstream of all of them, at the codec amp stage. Fixed by completing the Off-then-On
  bounce for both switches. The existing host test (`tests/shell/jack.sh`) had encoded the bug as
  correct ("speaker: headset L amp off") -- it was never actually verified against the vendor
  driver or real hardware, just reflected whatever the script happened to do. This prompted a new
  Hard Rule in `agent-startup.md`: read back live device state after a hardware-control script
  change, and never let a fake-hardware test's assertions just mirror whatever the script
  currently does.
- `cyore-audio` 15-second timeout on device due to POSIX subshell variable loss (2026-11-27):
  `exists() { list | grep -q ...; }` invoked `list() { [ -n "$LIST" ] || LIST=$(...); printf ...; }`
  on the left side of a pipeline. In POSIX ash/sh, pipeline elements execute in subshells, so `$LIST`
  was never retained in the parent process. Each of the ~20 control existence checks ran `amixer controls`
  anew, taking >15 seconds total. `cyore-core`'s 15s timeout killed the child before `flush_ctl` could
  apply the ALSA batch, leaving switches unconfigured (`Off`). Fixed by ensuring caching runs in the
  parent shell before piping (`ensure_list; printf '%s\n' "$LIST" | grep -q ...`), dropping execution to 2s.
  Also, MediaTek MT6357's `Speaker_Amp_Change(true)` only calls `TurnOnDacPower()` if `GetDLStatus() == false`.
  Therefore, `Audio_Amp_L/R_Switch` must be set `Off` before `Speaker_Amp_Switch On` so `GetDLStatus()` is false
  at the moment speaker DAC power is initialized.
- `/dev/null` can be a regular file (seen 2026-12-03: 0660 root, held an `stty: /dev/ttyGS1` error):
  `/dev` is the ramdisk's tmpfs with 0660 nodes, and a `2>/dev/null` before the node exists creates a
  file. Root shells do not notice; daemons that drop root (tor `User tor`) die with "/dev/null can't be
  opened". `cyore-init` now recreates the node first thing, but modes never stick: the frozen ramdisk
  init runs `busybox mdev -s` in an endless loop and resets every /dev node to 0660 root:root. So a
  daemon that drops root must not open /dev/null itself (tor: no RunAsDaemon, cyore-tor detaches it).
  Fixed 2026-12-03 (change app-nonroot-execution): `cyore-init` bind-mounts 0666 copies from
  `/run/cyore/dev` READ-ONLY over null/zero/full/random/urandom/tty; mdev's chmod gets EROFS, writes to a
  char device on a ro mount still work. Without it no non-root process can open /dev/null.
- The tablet's `ip route show` ends every line with a space; `while read -r l` strips it, so exact
  `grep -x` comparisons against a saved `ip route` file never match. cyore-vpn's `routes_restore` deleted
  every route on VPN off and could not re-add the default before its subnet (tablet offline, 2026-12-03).
  Compare trimmed lines; re-add link routes before gateway routes.
- curl refuses to resolve `.onion` names (RFC 7686) even when the system DNS can: test onion routing with
  `curl -H "Host: x.onion" http://<10.192.x.y automap IP>/` or a browser.
- Android's fixed uids are live on this tablet: vendor daemons keep them (gsm0710muxd runs as 1001 =
  AID_RADIO; 1000 = system, 1002 bluetooth, 1010 wifi, 1021 gps). Linux users for our own purposes must not
  use 1000-9999: the browsers were first made 1000/1001 and shared a uid with the modem mux (could signal it
  and open its nodes). App users are 61000+ and `cyore-ctl runas` refuses uid/gid < 10000 (2026-12-03).
- `reboot` inside the chroot does nothing (the ramdisk PID 1 ignores it; uptime unchanged). Reboot with
  `cyore-ctl-rs power reboot --yes` (through the core).
- The core's Close app sends SIGTERM to the pid it spawned, SIGKILL 3 s later, never to the process group.
  A shell launcher with a foreground child loses its child (orphaned, cleanup never runs): either `exec`
  the app (cyore-browser) or forward the signal and leave the cleanup to a detached job
  (cyore-torbrowser). Firefox needs more than 3 s to quit here.
- Mic capture (2026-12-08): `arecord -D hw:0,1 -f S16_LE -r 44100 -c 2 --period-size=1024
  --buffer-size=8192` does NOT hang the tablet (run 5x, 3-5 s each). Mic wiring per the driver and
  `/vendor/etc/audio_device.xml`: built-in AND headset mic both use ADC1/Preamp1 (left channel);
  `Audio_MicSource1_Setting` ADC1 = built-in (AIN0, MICBIAS0), ADC2 = headset (AIN1, MICBIAS1);
  `Audio_ADC_2_Switch` is the reference mic (AIN2, right channel). ADC1 On reads source + mode only
  at power-on and the bias only when no ADC is on: ADCs Off, mode, source, ADC1 On, preamp. The
  readback of `Audio_ADC_1_Sel` ("idle") is only a cache; power-on already selects Preamp.
  Both built-in mics work (speaker-tone loopback 2026-12-08: AIN0 and AIN2 both show the 440 Hz
  tone, AIN2 ~20 dB louder); the first "no tone" result was the trap below, not the mic.
- Changing PulseAudio's default source at runtime moved the speaker bridge's `parec` (cyore.monitor)
  onto the new source (2026-12-08: a live `set-default-source cyore_mic` silenced the speaker; every
  status looked healthy, the bridge just copied the silent mic FIFO). Set the default source only in
  system.pa, before clients connect; `cyore-sound keep` now restarts the bridge if its parec is not on
  cyore.monitor. Check with `pactl list source-outputs` (Source: must be the monitor's index).
- busybox `timeout` leaves its timer process behind (daemonized grandchild): outside a subreaper every
  call is a zombie under the ramdisk PID 1 (212 in 78 min from `cyore-sound keep`). Run loops that
  call it under `cyore-ctl subreap --` (cyore-init does for core, session and, since 2026-12-08,
  cyore-sound). Never wrap a long-running stream in it: the timer outlived a killed `arecord` and would
  have signalled a reused pid a day later.
- Camera via libacdk (2026-12-08, stills work; details `docs/plans/31-camera-acdk.md` section 10):
  (1) `MDK_OpenBypass` is exported only C++-mangled; a plain dlsym silently fell back to `MDK_Open`
  (real surfaceView = fb0 takeover). (2) Any vendor HIDL client (here libdpframework's PQ session in
  the pass-2 thread) hangs forever when `/dev/hwbinder` is accessible but no hwservicemanager runs:
  libhidl waits for `hwservicemanager.ready`. Hide hwbinder (cyore-camera: tmpfs over binderfs in the
  helper's namespace) instead of starting hwservicemanager. Symptom: "could not find match buffer" /
  "pass2 deque fail" every 30 s. (3) Preview struct offset 28 (OP type) picks Pure vs Eng mhal and
  GetPureRaw vs takePicture; JPEG needs non-zero. (4) Offset 8 = sensor test pattern (colour bars);
  the factory passes 1. Locate a stuck vendor thread with `strace -f` attached right after the
  helper starts (`PR_SET_NAME` lines map tids to names); /proc sampling misled here.
  (5) The property shim reads only the first 256 KiB of /tmp/wpd-props64 (last match wins): keep the
  file deduplicated or appended props are silently ignored. (6) libacdk's preview dump is a NEW file
  per frame (`acdkPrv2_<w>x<h>_<frame#>.yuy2`, never deleted): pick the highest number and delete the
  rest, or the viewfinder freezes on a stale frame and /data fills at ~2.5 MB/s. (7) After
  takePicture, PREVIEW_START in the same session gives no frames: reopen the session. (8) A
  "frames are changing" check must compare content, not mtime: the helper rewrote frame.ppm from the
  same stale dump and looked live. (9) busybox `timeout` runs its command in a NEW process group:
  killing the caller's group leaves the command running (camacdk survived a sensor switch and
  crashed the next session). Stop helpers gracefully and track the real pid.
