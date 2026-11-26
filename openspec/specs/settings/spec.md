# settings Specification

## Purpose
TBD - created by archiving change settings-manageability. Update Purpose after archive.

## Requirements

### Requirement: Manageable Power Settings
The Settings > Power screen SHALL provide a toggle for `stay_awake_while_charging` reflecting and updating `/etc/cyore/devd.json`, and SHALL accurately label the short power button tap action as "Sleep / wake".

#### Scenario: Toggle stay awake while charging
- **WHEN** the owner toggles "Stay awake while charging" in Settings > Power
- **THEN** the shell sends `set_setting("stay_awake_while_charging", value)` to `cyore-core`, updates `/etc/cyore/devd.json`, and reloads the battery configuration.

#### Scenario: Power button tap description
- **WHEN** viewing the power button behavior in Settings > Power
- **THEN** the row displays "Power button · tap" with value "Sleep / wake".

### Requirement: Manageable Sound Stack and Audio Route
The Settings > Sound screen SHALL provide an action button to restart the audio stack via `cyore-volume restart`, and display current sound output route status.

#### Scenario: Restart audio stack
- **WHEN** the owner taps "Restart audio service" in Settings > Sound
- **THEN** the shell sends `volume_restart` command to `cyore-core`, which triggers `/usr/local/sbin/cyore-volume restart` and shows a confirmation toast.

### Requirement: Removable Storage Visibility and Actions
The Settings > System screen SHALL display attached and mounted removable storage (MicroSD card, USB OTG drives) and provide one-shot mount and unmount controls.

#### Scenario: Removable storage display
- **WHEN** the owner views Settings > System
- **THEN** mounted removable media (`/mnt/sd`, `/mnt/usb/*`) or detection status is listed.

#### Scenario: Manual storage mount / unmount trigger
- **WHEN** the owner triggers "Mount all removable storage" or "Unmount" for a device
- **THEN** the core executes `/usr/local/sbin/cyore-storage` accordingly.
