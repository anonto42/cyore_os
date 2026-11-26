# Scope: root filesystem and device scripts

`scripts/build_rootfs.sh` (Alpine 3.24, package lists BASE_PKGS/GUI_PKGS; one Rust-only image),
overlay `config/rootfs/` (the old `config/rootfs-nopython/` overlay was merged into it on
2026-11-26). Boot order in `/sbin/walpad-init` (one copy): busybox links,
hwclock, devpts, super partitions (dmlinear), firmware binds, dropbear, walpad-wifi,
walpad-storage, walpad-audio, walpad-sound (PulseAudio, background), core, session. Shell tests: `tests/shell/run.sh` (fake roots).
