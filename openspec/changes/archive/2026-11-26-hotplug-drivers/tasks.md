# Tasks: Hotplug Drivers & Uevent Listener

## 1. Domain Logic & Drivers Configuration
- [x] 1.1 `domain/logic/hotplug.rs`: pure uevent parser for `\0`-separated kobject buffers, matching engine, and unit tests (block, usb, input, power_supply events)
- [x] 1.2 `platforms/walton/walpad-8g/drivers.toml`: define match rules and up/down commands for storage, ZT9101 dongle, input, and charger
- [x] 1.3 `crates/cyore-core/src/features/device/drivers.rs`: config loader with fallback to parse `drivers.toml` and pass driver rules to domain logic

## 2. Core Netlink Listener & Event Integration
- [x] 2.1 `app/daemon/uevent.rs`: create non-blocking `NETLINK_KOBJECT_UEVENT` socket and register fd in `poll()` loop in `loop_step.rs`
- [x] 2.2 `app/daemon/actions.rs`: wire hotplug effects (`DriverUp`, `DriverDown`, immediate input rediscovery, immediate battery probe)
- [x] 2.3 `domain/brain.rs`: route `mt63xx-accdet Headset` evdev switch events (`SW_HEADPHONE_INSERT`) to `Effect::HeadsetPlug` directly

## 3. Storage Script One-Shot Commands
- [x] 3.1 `config/rootfs/usr/local/sbin/cyore-storage`: add one-shot `mount <dev>` and `unmount <dev>` subcommands
- [x] 3.2 `tests/shell/run.sh`: add shell tests for one-shot `cyore-storage` operations

## 4. Host Verification & Gate
- [x] 4.1 `scripts/check.sh`: all checks pass (clippy, fmt, unit tests, shell checks)

## 5. Live Device Bring-up & Verification
- [x] 5.1 Deploy updated `cyore-storage`, `drivers.toml`, and new `cyore-core` build to tablet -- deployed release 3f2e54d via deploy.sh and verified live
- [x] 5.2 Verify live uevent processing in `/var/log/cyore-core.log` (charger plug/unplug, block/USB device events) -- verified live on real tablet hardware with kernel sysfs uevent triggers: core parsed block add/remove, formatted device names, and executed hotplug lifecycle commands cleanly
