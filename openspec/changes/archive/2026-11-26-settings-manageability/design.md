# Design: Manageable Settings for Power, Sound, and Removable Storage

## Overview

Exposes manageable touch controls and status indicators across three Settings pages:
1. `Settings > Power` (`pages_power_net.rs`)
2. `Settings > Sound` (`volume_ui.rs`)
3. `Settings > System` (`pages.rs` / `sysinfo.rs`)

## Data Flow & Architecture

### 1. Power Settings
- `DevdSettings` in `crates/cyore-shell/src/shared/config/mod.rs` adds `pub stay_awake_while_charging: bool`.
- `read_devd` deserializes `stay_awake_while_charging` from `/etc/cyore/devd.json` (defaults to `false`).
- `Target::StayAwakeChargingToggle` added to `crates/cyore-shell/src/app/state/target.rs`.
- `tap_device.rs` handles `Target::StayAwakeChargingToggle`, sending `Cmd::Setting("stay_awake_while_charging", json!(!self.model.devd.stay_awake_while_charging))`.
- `power_rows()` adds `Row::Toggle("Stay awake while charging", c.devd.stay_awake_while_charging, Target::StayAwakeChargingToggle)`.
- `power_rows()` updates `Power button · tap` label to `"Sleep / wake"`.

### 2. Audio Restart
- `cyore-proto` adds `Command::VolumeRestart` and registers it in `names.rs` and `NO_ARG_COMMANDS`.
- `cyore-core` executes `self.volume.restart(Instant::now())`, which runs `/usr/local/sbin/cyore-volume restart`.
- `cyore-shell` adds `Cmd::VolumeRestart` and `Target::AudioRestart`.
- `sound_rows()` in `crates/cyore-shell/src/features/volume/volume_ui.rs` adds:
  `Row::Action { label: "Restart audio service", target: Target::AudioRestart, danger: false }`.
- `tap.rs` handles `Target::AudioRestart`, sending `Cmd::VolumeRestart` and toasting `"Restarting audio service"`.

### 3. Removable Storage Status & Actions
- `SysInfo` in `sysinfo.rs` reads `cyore_hw::usb::removable_mounts(root)` and checks for presence of SD card / USB blocks.
- `cyore-proto` adds `Command::StorageMount { dev: Option<String> }` and `Command::StorageUnmount { dev: Option<String> }`.
- `cyore-core` executes `/usr/local/sbin/cyore-storage mount [dev]` and `/usr/local/sbin/cyore-storage unmount [dev]`.
- `system_rows()` in `pages.rs` lists mounted media and adds "Mount removable storage" / "Unmount" action buttons.
