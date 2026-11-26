## ADDED Requirements

### Requirement: Branded, explains itself
The rescue screen SHALL identify itself as Cyore, not the hardware model, and SHALL show the
recorded reason it is on screen whenever one exists on disk.

#### Scenario: a rescue reason is on disk
- **WHEN** `cyore-rescue` has written a reason (either `/run/cyore/rescue.d/reason` or, when padui
  runs un-chrooted from the ramdisk, `/newroot/run/cyore/rescue.d/reason`)
- **THEN** padui's first screen shows that reason in plain words, not the tile home screen

#### Scenario: no rescue reason (safe mode, or no rootfs at all)
- **WHEN** no reason file exists on either path
- **THEN** padui shows the existing tile home screen unchanged

### Requirement: A way back without a reboot
The owner SHALL be able to ask the system to retry starting the normal session from the rescue
screen, and the rescue screen SHALL stop drawing once that retry succeeds, without needing to
exit (so the ramdisk's or `cyore-rescue`'s own restart loop never gets a chance to draw over the
now-healthy session).

#### Scenario: retry succeeds
- **WHEN** the owner taps Retry
- **THEN** the stuck session is cleared and restarted, and once `/run/walpad-ok` (or
  `/newroot/run/walpad-ok`) appears, padui stops drawing and does not exit

#### Scenario: retry does not succeed within the wait
- **WHEN** `/run/walpad-ok` does not appear within the wait
- **THEN** padui shows the reason screen again so the owner can retry or read the reason once more

### Requirement: Diagnostics stay reachable
The existing battery, touch test, button test, brightness and status screens SHALL remain
reachable from the rescue screen.

#### Scenario: owner wants more detail
- **WHEN** the owner taps Diagnostics from the reason screen
- **THEN** the existing tile screens open exactly as they do today
