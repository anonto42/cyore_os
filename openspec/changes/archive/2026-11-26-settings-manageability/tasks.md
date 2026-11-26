# Tasks: Manageable Settings for Power, Sound, and Removable Storage

## 1. Power Settings
- [x] 1.1 Add `stay_awake_while_charging` to `DevdSettings` in `cyore-shell` with default `false`.
- [x] 1.2 Add `Target::StayAwakeChargingToggle` to `Target` enum in `cyore-shell`.
- [x] 1.3 Handle `Target::StayAwakeChargingToggle` in `tap_device.rs` emitting `Cmd::Setting("stay_awake_while_charging", ...)`.
- [x] 1.4 Add `Row::Toggle("Stay awake while charging", ...)` and update `Power button · tap` to `"Sleep / wake"` in `power_rows`.

## 2. Sound Settings & Service Restart
- [x] 2.1 Add `Command::VolumeRestart` in `cyore-proto` and register in `names.rs`.
- [x] 2.2 Add `Volume::restart` in `cyore-core` invoking `cyore-volume restart`.
- [x] 2.3 Wire `Command::VolumeRestart` in `execute.rs`.
- [x] 2.4 Add `Cmd::VolumeRestart` and `Target::AudioRestart` in `cyore-shell`.
- [x] 2.5 Add "Restart audio service" action row in `sound_rows`.

## 3. Removable Storage Visibility & Controls
- [x] 3.1 Add `Command::StorageMount` and `Command::StorageUnmount` in `cyore-proto`.
- [x] 3.2 Add storage command handling in `cyore-core` calling `cyore-storage`.
- [x] 3.3 Add removable storage gathering to `SysInfo` in `cyore-shell`.
- [x] 3.4 Expose storage rows and mount/unmount triggers in `Settings > System`.

## 4. Verification & Deployment
- [x] 4.1 Update shell golden tests and unit tests for row changes.
- [x] 4.2 Run `bash scripts/check.sh` and ensure `ALL CHECKS PASSED`.
- [x] 4.3 Deploy to tablet (`192.168.0.109`) and verify settings live on device.
