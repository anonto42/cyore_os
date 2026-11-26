# Proposal: Hotplug Drivers & Uevent Listener

## Why

Owner request 2026-11-26 (`docs/plans/52-power-drivers-display-cleanup.md`, Part 2 A): drivers turn on when hardware is plugged in and off when removed. Today, hardware discovery on the WalPad 8G is largely timer-polled (e.g., `cyore-storage` polling every 3 s, battery polling every 10 s, headphone jack polling every 2 s) or entirely manual (e.g. ZT9101 USB Wi-Fi dongle requires `cyore-usbmode up`, and USB mice/keyboards are ignored). Polling consumes unnecessary CPU cycles and causes visible latency, while unhandled devices fail to work.

Listening to Linux kernel uevents via `NETLINK_KOBJECT_UEVENT` allows `cyore-core` to react instantly (< 100 ms) to hardware changes, load/unload device drivers cleanly, mount/unmount media dynamically, and inject USB input.

## What Changes

- **Kernel uevent listener**: `cyore-core` opens a non-blocking `NETLINK_KOBJECT_UEVENT` socket and registers it into the daemon's existing `poll()` event loop.
- **Pure hotplug logic (`domain/logic/hotplug.rs`)**: Parses `add` and `remove` uevents (subsystem, devpath, USB vid:pid, block partition, input name) into pure effects: `Effect::DriverUp(id)` and `Effect::DriverDown(id)`.
- **Data-driven driver configuration (`platforms/walton/walpad-8g/drivers.toml`)**: Specifies matching criteria (subsystem, vendor/product ID, glob) and lifecycle hooks for each supported peripheral:
  - **SD card & USB disks (`subsystem=block`)**: Trigger one-shot `cyore-storage mount <dev>` and `cyore-storage unmount <dev>` immediately on attach/detach, retaining a slow 30 s safety poll fallback.
  - **ZT9101 Wi-Fi Dongle (`2310:1a2b`)**: Automatically invokes `cyore-usbmode up` on plug, and `cyore-usbmode down` (with grace delay) on unplug.
  - **USB Mouse & Keyboard (`subsystem=input`)**: Core automatically opens new evdev nodes and routes input through the existing input/XTEST injection path.
  - **Headphone Jack (`mt63xx-accdet`)**: Switches from the 2 s sysfs polling loop to instant evdev switch events (`SW_HEADPHONE_INSERT`).
  - **Charger (`subsystem=power_supply`)**: Triggers immediate battery/charger status refresh on cable plug/unplug.

### Out of Scope
- Unloading CONNSYS Wi-Fi, Bluetooth, or GPS modules on idle: `rmmod` of CONNSYS modules triggers MediaTek hardware watchdog resets (documented in `known-issues.md`); those remain strictly switch-driven.
- Modifying the frozen ramdisk `/init-os` or Android vendor property shim.

## Device Risk
- **Partitions / flash**: None. Zero partitions written or modified.
- **Kernel / modules**: Userspace daemon only. Modules loaded are standard out-of-tree drivers already tested (`zt9101.ko`, `mt6357-accdet.ko`).
- **Secrets**: No secrets or credentials handled or logged.
- **Verification on tablet**: Verified live over SSH with USB mouse, USB flash drive, MicroSD card, and charger plug/unplug events, observing `/var/log/cyore-core.log` and checking mount states and driver loads.

## Capabilities

### New Capabilities
- `hotplug`: Dynamic peripheral lifecycle management via kernel uevents, driving automatic storage mounting, USB accessory handling, input routing, and power supply updates.

### Modified Capabilities
*(None; this introduces uevent-driven hotplug without breaking existing manual/polled fallback behaviors.)*

## Impact
- `crates/cyore-core`: Netlink socket in event loop (`app/daemon/loop_step.rs`), `domain/logic/hotplug.rs`, `app/daemon/actions.rs` effect executor.
- `platforms/walton/walpad-8g/drivers.toml`: Profile-based driver match rules and actions.
- `config/rootfs/usr/local/sbin/cyore-storage`: One-shot mount/unmount commands.
