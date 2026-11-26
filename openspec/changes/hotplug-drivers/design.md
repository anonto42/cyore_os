# Design: Hotplug Drivers & Uevent Listener

## Context

Hardware discovery on WalPad 8G currently relies on periodic polling loops (`cyore-storage` every 3 s, battery every 10 s, jack every 2 s) or manual intervention (`cyore-usbmode up` for ZT9101). Linux kernels broadcast hardware lifecycle notifications as netlink kobject uevents. `cyore-core` already runs a single non-blocking `poll()` event loop in `app/daemon/loop_step.rs`.

See `proposal.md` for background and motivation.

## Goals / Non-Goals

**Goals:**
- Open a non-blocking `NETLINK_KOBJECT_UEVENT` socket in `cyore-core` and integrate it into the `poll()` event loop.
- Implement pure domain logic in `domain/logic/hotplug.rs` to parse uevents and match against driver rules.
- Load driver configurations from `platforms/walton/walpad-8g/drivers.toml`.
- Support event-driven storage mounting (`cyore-storage`), ZT9101 dongle loading (`cyore-usbmode`), USB input discovery, and instant charger / audio jack reactions.

**Non-Goals:**
- Hot-unloading CONNSYS modules (`wlan_drv_gen4m`, `wmt_drv`) — dangerous on MT6765, triggers watchdog resets.
- Modifying `/init-os` ramdisk or vendor property shims.
- Implementing userspace USB device drivers (kernel handles device enumeration; we handle module loading, configuration, and mounts).

## Decisions

### 1. Raw Netlink Socket in Event Loop
- **Decision**: Open `socket(AF_NETLINK, SOCK_RAW | SOCK_NONBLOCK | SOCK_CLOEXEC, NETLINK_KOBJECT_UEVENT)` directly, bind to `nl_groups = 1`, and add the fd to `Daemon::poll()`.
- **Rationale**: Minimal overhead, zero new C dependencies, standard Linux kernel interface that works consistently regardless of which init or mdev helper was invoked at boot.
- **Alternatives considered**:
  - `udev` daemon / `libudev`: Heavy, incompatible with our lightweight Alpine rootfs and requires cgroups/systemd infrastructure not present here.
  - Script-based `mdev` helper: Would fork a shell process for every uevent, creating load spikes.

### 2. Pure Hotplug Matching Logic
- **Decision**: Parse the `\0`-separated uevent buffer into a structured `Uevent` struct (`action`, `subsystem`, `devpath`, `properties: HashMap<String, String>`). Feed this into `HotplugLogic::on_uevent(&self, &Uevent) -> Vec<Effect>`.
- **Rationale**: Keeps `cyore-core`'s domain logic 100% testable with unit tests using recorded uevent strings without needing real hardware or root privileges.

### 3. Data-Driven `drivers.toml`
- **Decision**: Define driver match rules and actions in `platforms/walton/walpad-8g/drivers.toml` rather than hardcoding in Rust.
- **Rationale**: Clean separation of platform-specific hardware rules from core logic; allows adding or adjusting driver rules without recompiling Rust binaries.
- **Format**:
  ```toml
  [[driver]]
  id = "zt9101"
  subsystem = "usb"
  usb_id = "2310:1a2b"
  up = "cyore-usbmode up"
  down = "cyore-usbmode down"
  timeout_ms = 8000

  [[driver]]
  id = "storage"
  subsystem = "block"
  devname_pattern = "sd*|mmcblk1p*"
  up = "cyore-storage mount {dev}"
  down = "cyore-storage unmount {dev}"
  timeout_ms = 5000
  ```

### 4. Direct Event Route for Jack and Input
- **Decision**:
  - For `input` subsystem events: trigger immediate `inputs.discover(root)` in `cyore-core` to open the new evdev node without waiting for the 5 s rediscovery timer.
  - For `mt63xx-accdet Headset` (`SW_HEADPHONE_INSERT`): handle the evdev switch event in `on_event` directly, triggering `Effect::AudioRoute`.
  - For `power_supply` subsystem events: trigger `Effect::BatteryProbe` immediately.

## Risks / Trade-offs

- **[Risk] High volume of kernel uevents during boot or bursty device changes** → Mitigation: Process incoming socket buffer non-blockingly up to a bounded maximum per loop tick (e.g. 16 events per poll turn); never block inside the parser.
- **[Risk] Block device partition racing (partition table not yet read when block dev adds)** → Mitigation: Match partition devices specifically (`mmcblk1p*`, `sd*1`) or allow `cyore-storage` one-shot command to discover available partitions with a small retry.
- **[Risk] Command hangs during driver up/down** → Mitigation: Every effect execution runs via child process spawn with strict timeouts (`timeout_ms`), killing runaway tasks after the deadline.

## Migration Plan

1. Deploy updated `cyore-storage` supporting one-shot `mount <dev>` / `unmount <dev>`.
2. Add `platforms/walton/walpad-8g/drivers.toml` to rootfs.
3. Build and deploy `cyore-core` with netlink uevent listener.
4. Verify on live tablet: attach/detach USB drive, verify `/var/log/cyore-core.log` logs `DriverUp`/`DriverDown` and auto-mounts.
