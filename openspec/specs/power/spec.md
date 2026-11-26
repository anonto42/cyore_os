# power Specification

## Purpose
TBD - created by archiving change sleep-mode-cpu-profiles. Update Purpose after archive.

## Requirements

### Requirement: CPU profile follows activity
The system SHALL run an Active, Idle or Off CPU profile depending on screen state and recent
input, SHALL never take the boot CPU (cpu0) offline in any profile, and SHALL start in Active on
every core start.

#### Scenario: idle on the home screen
- **WHEN** the screen is on and no touch or key has arrived for `idle_after_s`
- **THEN** the system enters Idle: cpu0 and the little cluster stay online, the rest go offline,
  and the little cluster's maximum frequency is capped

#### Scenario: a touch arrives while idle
- **WHEN** a touch or key event arrives in any profile other than Active
- **THEN** the system returns to Active before the event is otherwise handled

#### Scenario: screen off
- **WHEN** the screen turns off, by the idle timeout, the power key, or Sleep
- **THEN** the system enters Off: only cpu0 stays online, governor powersave

#### Scenario: busy without touch input
- **WHEN** the system is in Idle and the 1-minute load average rises above the configured
  threshold
- **THEN** the system returns to Active, the same as a touch would

#### Scenario: a core write disagrees on read-back
- **WHEN** writing a core online/offline or frequency file succeeds but a read-back does not match
  the requested value
- **THEN** the system logs it and keeps running in whatever state the hardware actually reports,
  never retrying in a way that could block

### Requirement: Sleep freezes the session, not the device
Sleep SHALL stop the session's own processes (the graphical session and whatever it launched)
without stopping the core, networking, or the ability to wake on the power key, SHALL force the
Off CPU profile, and SHALL fall back to plain Screen off instead of Sleep when music is playing, a
call is active, the hotspot is on, or keep-awake-while-charging is set.

#### Scenario: entering Sleep
- **WHEN** the owner chooses Sleep (power key short press, or the power menu) and none of the
  fallback conditions apply
- **THEN** the backlight turns off, the session's cgroup is frozen, and the CPU profile becomes Off

#### Scenario: waking from Sleep
- **WHEN** the owner presses the power key once while asleep
- **THEN** the cgroup is thawed, the CPU profile returns to Active, the backlight turns back on,
  and the session repaints

#### Scenario: a fallback condition applies
- **WHEN** music is playing, a call is active, the hotspot is on, or keep-awake-while-charging is
  set, and the owner chooses Sleep
- **THEN** the system enters plain Screen off instead, and says so is not an error

### Requirement: Power key short press toggles Sleep
A short press of the power key SHALL toggle Sleep when the screen is on, and SHALL wake the
device when it is asleep or the screen is off. A long press SHALL still open the power menu, which
gains a Sleep item next to Screen off, Restart and Shut down.

#### Scenario: short press while awake
- **WHEN** the screen is on and the power key is pressed and released in under 1 s
- **THEN** the device enters Sleep (or plain Screen off, under the fallback conditions above)

#### Scenario: short press while asleep or screen off
- **WHEN** the device is asleep or the screen is off and the power key is pressed and released
- **THEN** the device wakes
