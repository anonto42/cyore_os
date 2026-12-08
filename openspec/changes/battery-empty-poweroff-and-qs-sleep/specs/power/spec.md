## ADDED Requirements

### Requirement: Power off when the battery is empty

The core SHALL power the device off safely (sync, `poweroff -f`) when, while discharging, the shown
battery percent is at or below the owner's `shutdown_pct` (default 0) for 3 consecutive readings
and the battery voltage is below 3650 mV.

#### Scenario: battery reaches 0 %
- **WHEN** the battery discharges and the shown percent stays at 0 % for 30 s with the voltage below 3650 mV
- **THEN** the core logs `battery empty (0%): safe power-off` and powers off

#### Scenario: percent wrong but voltage healthy
- **WHEN** the shown percent is 0 % but the voltage is 3900 mV
- **THEN** the device keeps running

#### Scenario: charging
- **WHEN** the charger is connected
- **THEN** the percent rule never powers off

### Requirement: Sleep in Quick Settings

The Quick Settings dropdown SHALL offer Sleep directly under Screen off, acting on a second tap
within 3 s.

#### Scenario: two taps
- **WHEN** the owner taps Sleep twice within 3 s
- **THEN** the dropdown closes and the shell sends `sleep`
