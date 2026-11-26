# Spec Delta: hotplug

## Purpose

Detects hardware peripheral attach and detach events via kernel uevents and automatically dispatches driver lifecycle hooks, storage mounting, input routing, and power supply updates.

## ADDED Requirements

### Requirement: Uevent-driven peripheral detection
The system SHALL listen for kernel kobject uevents via a non-blocking Netlink socket in the main event loop and process attach and detach events without polling.

#### Scenario: Block device attach
- **WHEN** an SD card or USB storage device is inserted emitting a block subsystem `add` uevent
- **THEN** the system identifies the device and dispatches the mount driver action within 1 second

#### Scenario: Block device detach
- **WHEN** a storage device is unplugged emitting a block subsystem `remove` uevent
- **THEN** the system dispatches the unmount action immediately and releases the mountpoint

#### Scenario: USB device attach
- **WHEN** a matching USB peripheral (such as the ZT9101 Wi-Fi dongle or a USB mouse) is connected
- **THEN** the system triggers the peripheral's configured attach action or opens the corresponding evdev reader

#### Scenario: USB device detach
- **WHEN** a connected USB peripheral is disconnected
- **THEN** the system closes the device handle and executes any configured teardown or module unload command

### Requirement: Data-driven driver dispatch
The system SHALL match incoming uevents against a structured driver configuration table specifying subsystem, device identifier patterns, and attach/detach actions with timeouts.

#### Scenario: Driver lifecycle execution
- **WHEN** an event matches a configured driver entry
- **THEN** the system runs the defined attach or detach command asynchronously with an execution timeout and logs the result

#### Scenario: Driver execution failure
- **WHEN** a driver attach or detach command fails or exceeds its timeout
- **THEN** the system logs the failure without blocking the event loop and retains system stability

### Requirement: Event-driven jack and charger notifications
The system SHALL handle headphone jack insertion/removal and charger state transitions via instant event notifications rather than periodic polling.

#### Scenario: Headphone jack plug and unplug
- **WHEN** an evdev `SW_HEADPHONE_INSERT` switch event is received from the headset input device
- **THEN** the system immediately routes audio to headphones or reverts back to the speaker

#### Scenario: Charger state transition
- **WHEN** a `power_supply` subsystem uevent is received indicating charger plug or unplug
- **THEN** the system immediately updates the battery charging state and publishes a status update
