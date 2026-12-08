# Battery empty power-off, charge limit 98/99 %, Quick Settings Sleep, no left indicator bars

## Why

Owner request 2026-12-08: the tablet should power itself off once the battery reaches 0 % (below
1 %), charge up to 99 % or 100 % and no more, with both controlled from Settings > Power; the top
bar dropdown has Screen off but no Sleep (wanted directly under Screen off); and the power menu
buttons (and every other button, the sidebar's active tab, ...) carry a left-side highlight bar the
owner does not want anywhere in the OS.

## What changes

- cyore-core battery guard: new rule "empty by percent": while discharging, when the shown percent
  (estimator or gauge) is at or below `shutdown_pct` (devd.json, 0-10, default 0) for 3
  consecutive 10 s readings and the terminal voltage is below 3650 mV (a stale or confused percent
  never powers off a healthy battery), log, sync and `poweroff -f` (same path as the voltage rule).
  The voltage rule stays as the emergency floor; its default drops 3350 -> 3300 mV so the percent
  rule normally acts first.
- `set_setting` accepts `shutdown_pct` (0-10).
- Settings > Power: "Power off at battery" (0 % (Empty), 1, 2, 3, 5 %), "Shuts down below" renamed
  "Emergency cut-off below" (3200-3450 mV); Charge limit choices 80, 85, 90, 95, 98, 99, 100 %.
- Quick Settings: Rotation and Theme share one row (two half tiles) so a Sleep row fits under
  Screen off in landscape; Sleep needs two taps within 3 s like Screen off.
- cyore-ui: no left indicator bar on buttons, active boxes (sidebar, keyboard modifiers), the power
  menu focus, toasts, banners, the volume OSD or status chips. Fill/tint changes stay.

## Out of scope

Changing the estimator, the charger driver, or the message bubbles' side marks.

## Device risk

None for partitions. A wrong percent could power the tablet off early: guarded by discharging,
3 readings and the 3650 mV ceiling.

## Secrets impact

None.

## Verification

Host: battery guard unit tests, shell state tests, golden snapshots, `scripts/check.sh`. Tablet:
Settings > Power rows cycle and persist in /etc/cyore/devd.json; Quick Settings Sleep enters
Sleep; power menu without left bars. The 0 % power-off itself is verified on the next full
discharge (core log line `battery empty (0%): safe power-off`).
