# Proposal: Manageable Settings for Power, Sound, and Removable Storage

## Why

Owner request 2026-11-26: "okay and make sure that thows have to managable from the settings".
Recently implemented features (Sleep mode, CPU Active/Idle/Off profiles, `stay_awake_while_charging` fallback, `cyore-volume restart`, and hotplugged removable storage mounting) need user-facing controls and visibility in `cyore-shell` Settings so the tablet owner can configure and monitor them directly from the touch UI.

Currently:
1. `stay_awake_while_charging` is supported in `cyore-core` battery policy and persisted in `/etc/cyore/devd.json`, but `cyore-shell` has no toggle for it in Settings > Power.
2. The Power button tap action in Settings > Power still displays "Screen off / on", whereas a short press now initiates Sleep mode (with wake).
3. Settings > Sound provides volume, mute, and test tone, but lacks an action to restart the audio stack (`cyore-volume restart`) when the audio subsystem or PMIC sleep requires recovery, and lacks direct audio output routing feedback.
4. Settings > System shows root filesystem storage usage but does not show connected removable storage (MicroSD card, USB drives on OTG) or provide manual mount/unmount triggers.

## What Changes

1. **Power Settings (`Settings > Power`)**:
   - Add "Stay awake while charging" toggle (`stay_awake_while_charging`), persisting to `/etc/cyore/devd.json` via `set_setting`.
   - Update "Power button · tap" description from "Screen off / on" to "Sleep / wake" to reflect current hardware behavior.
   - Deserialize `stay_awake_while_charging` in `DevdSettings` in `cyore-shell`.
2. **Sound Settings (`Settings > Sound`)**:
   - Add "Restart audio service" action button in `Settings > Sound`.
   - Add `Command::VolumeRestart` in `cyore-proto`, IPC handler in `cyore-core` invoking `cyore-volume restart`, and `Target::AudioRestart` in `cyore-shell`.
   - Expose explicit output route selector/indicator (Speaker vs Headphones) in `sound_rows`.
3. **Removable Storage (`Settings > System`)**:
   - Gather mounted removable storage paths (`cyore_hw::usb::removable_mounts`) and presence of SD/USB block devices.
   - Display removable storage rows (e.g. "SD card: Mounted at /mnt/sd" or "SD card: Not inserted").
   - Add "Mount all storage" / "Unmount" action triggers in `Settings > System` calling `cyore-storage once` or `cyore-storage unmount` via IPC commands `Command::StorageMount` / `Command::StorageUnmount`.

### Out of Scope
- Partition re-formatting or filesystem creation (FUSE/native mounting only).
- Android vendor binary changes.

## Device Risk
- **Partitions / flash**: None. Zero partitions modified.
- **Kernel / modules**: None. Standard userspace configuration and scripts.
- **Secrets**: None.

## Capabilities

### Modified Capabilities
- `settings`: Expose manageable controls for power sleep/charging policy, audio service restart, and removable storage mount lifecycle.
