# Project Memory (WalPad 8G)

## Goal

Walton WalPad 8G (MediaTek MT6765, aarch64) as a standalone Linux tablet: touch, buttons,
Wi-Fi, browser, terminal, files, SIM. Android cannot be restored (no official boot images).
IchiBazar is no longer hosted here; do not restore Caddy/Cloudflare/Redis/Next/Go unless asked.

## Shape

- Boot: `boot_a` = `build/android-restore/boot_a-os.img` (ramdisk `config/boot/init-os` mounts
  `userdata` and runs `/sbin/cyore-init` in a **chroot**; kernel threads keep the ramdisk root).
- Root fs: Alpine 3.24 on `userdata`, built by `scripts/build_rootfs.sh`
  (one image since 2026-11-26: Rust runtime, no Python; overlay `config/rootfs/`).
- Rust workspace `crates/`: cyore-core (device daemon, IPC `/run/cyore/control.sock`),
  cyore-shell (touch UI, tiny-skia, X client), cyore-ui, cyore-proto, cyore-ctl, cyore-x.
- C tools: `tools/fbmirror` (Xvfb -> /dev/fb0), `tools/propshim[32]` (Android property shim),
  `tools/padui` (rescue UI), `tools/dmlinear`.
- Session: Xvfb 1280x1280 + openbox + cyore-shell; apps by id from `/etc/cyore/apps.json`
  (browser, terminal `st`, files `pcmanfm`).
- Plans/contracts: `docs/rust/CONTRACTS.md` (IPC), `docs/rust/UI.md`, `docs/rust/TASKS.md`,
  `docs/rust/FLASH-RUNBOOK.md`; history: `docs/plans/99-status-log.md`.

## Device state (2026-11-10)

- Running the no-Python image; updates go over SSH (no reflash needed). IP changes with DHCP:
  `build/ssh/config` host `cyore` (separate known_hosts).
- Works: touch, Wi-Fi (firmware via /proc/2/root bind), time (NTP + RTC, Asia/Dhaka), SD card +
  USB disks (`cyore-storage`, exFAT/NTFS via FUSE), speaker (`cyore-audio`, asound.conf),
  terminal (devpts), system keyboard, mouse pad, wallpaper UI, Wi-Fi switch + hotspot code.
- Modem: `cyore-modem start` boots MD1; AT on `/dev/radio/pttycmd1`; SIM ready, registered
  (Grameenphone); PDP context gets an IP but ccmni traffic does not flow yet (NetAgent
  `AT+EIF ... ifst` confirm unknown).
- GPS: `cyore-gps start` runs mnld; positions not exported yet (mnl2hal socket protocol).
- Not possible on this kernel without new modules: Bluetooth (needs hci_vhci.ko), camera (HAL
  only); research and agents in `history/` handoffs.

## References (load when relevant)

- Hardware, partitions, input, display: `memory/hardware.md`
- Known issues and traps: `memory/known-issues.md`
- Settled decisions: `memory/decisions.md`
- Legacy SD-card/server flows (inactive): `memory/legacy.md`
- Identify a USB Wi-Fi dongle's chip and Linux driver (host PC, ZT9101 example): `memory/usb-dongle-identify.md`
- Daily history: `history/YYYY-MM-DD/`
