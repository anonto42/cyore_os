use super::*;

fn key(code: u16, value: i32) -> InputEvent {
    InputEvent {
        sec: 0,
        usec: 0,
        kind: EV_KEY,
        code,
        value,
    }
}
fn brain() -> Brain {
    Brain::new("", "", "", Some(120), 0)
}
fn tick(b: &mut Brain, now: Ms) -> Vec<Effect> {
    b.tick(now, &mut || None, &mut RawBattery::default, &mut || None)
}

#[test]
fn long_power_press_opens_the_menu_once_and_short_press_activates_it() {
    let mut b = brain();
    assert!(b.on_event(Role::Key, &key(KEY_POWER, 1), 0).is_empty());
    assert!(!tick(&mut b, 900).contains(&Effect::PowerMenuOpen));
    assert!(tick(&mut b, 1000).contains(&Effect::PowerMenuOpen));
    assert!(!tick(&mut b, 1100).contains(&Effect::PowerMenuOpen));
    b.on_event(Role::Key, &key(KEY_POWER, 0), 1200);
    // menu open: a short press activates the focused item instead of toggling the screen
    b.menu_open = true;
    b.on_event(Role::Key, &key(KEY_POWER, 1), 2000);
    let fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 2100);
    assert_eq!(fx, vec![Effect::PowerMenuActivate]);
}

#[test]
fn volume_keys_go_to_the_shell_while_its_menu_is_open() {
    let mut b = brain();
    b.shell_keys = true;
    let down = b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 1), 10);
    let up = b.on_event(Role::Key, &key(KEY_VOLUMEUP, 1), 20);
    assert!(down.contains(&Effect::ShellKey(ShellInput::VolumeDown)));
    assert!(up.contains(&Effect::ShellKey(ShellInput::VolumeUp)));
    // releases and the later tick produce no volume gesture
    let mut all = b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 0), 60);
    all.extend(b.on_event(Role::Key, &key(KEY_VOLUMEUP, 0), 80));
    all.extend(tick(&mut b, 800));
    assert!(
        !all.iter().any(|e| matches!(e, Effect::Action(_))),
        "{all:?}"
    );
}

#[test]
fn volume_keys_follow_the_gestures_when_no_menu_is_open() {
    let mut b = brain();
    let fx = b.on_event(Role::Key, &key(KEY_VOLUMEUP, 1), 10);
    assert!(!fx.iter().any(|e| matches!(e, Effect::ShellKey(_))));
    b.on_event(Role::Key, &key(KEY_VOLUMEUP, 0), 60);
    let fx = tick(&mut b, 600);
    assert!(
        fx.iter().any(|e| matches!(e, Effect::Action(_))),
        "single press after the tap window is a volume action: {fx:?}"
    );
}

#[test]
fn a_short_power_press_that_turns_the_screen_off_locks_and_waking_does_not() {
    let mut b = brain();
    b.on_event(Role::Key, &key(KEY_POWER, 1), 1000);
    let mut fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 1100);
    fx.extend(tick(&mut b, 1200));
    assert_eq!(b.screen.state(), ScreenState::Off);
    assert!(fx.contains(&Effect::LockNow), "{fx:?}");
    // the press that wakes it again locks nothing
    b.on_event(Role::Key, &key(KEY_POWER, 1), 5000);
    let mut fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 5100);
    fx.extend(tick(&mut b, 5200));
    assert_ne!(b.screen.state(), ScreenState::Off);
    assert!(!fx.contains(&Effect::LockNow), "{fx:?}");
}

#[test]
fn a_short_power_press_enters_sleep_and_the_next_one_wakes() {
    let mut b = brain();
    b.on_event(Role::Key, &key(KEY_POWER, 1), 1000);
    let fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 1100);
    assert!(fx.contains(&Effect::Sleep(true)), "{fx:?}");
    assert!(!fx.contains(&Effect::Sleep(false)), "{fx:?}");

    b.on_event(Role::Key, &key(KEY_POWER, 1), 2000);
    let fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 2100);
    assert!(fx.contains(&Effect::Sleep(false)), "{fx:?}");
    assert!(!fx.contains(&Effect::Sleep(true)), "{fx:?}");
}

#[test]
fn the_idle_screen_off_timeout_never_emits_sleep() {
    let mut b = brain();
    b.screen.set_cfg(crate::logic::screen_timeout::Cfg {
        off_after_s: 1,
        dim_after_s: 0,
        ..Default::default()
    });
    let fx = tick(&mut b, 1_100);
    assert_eq!(b.screen.state(), ScreenState::Off);
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::Sleep(_))),
        "the idle timeout must only ever turn the screen off, never enter Sleep: {fx:?}"
    );
}

#[test]
fn a_plain_idle_screen_off_wakes_on_a_key_without_touching_sleep() {
    // A screen off by the idle timeout (not Sleep) is not frozen: a key wakes the backlight as
    // normal and never emits an Effect::Sleep (there is nothing to thaw).
    let mut b = brain();
    b.screen.set_cfg(crate::logic::screen_timeout::Cfg {
        off_after_s: 1,
        dim_after_s: 0,
        ..Default::default()
    });
    tick(&mut b, 1_100);
    assert_eq!(b.screen.state(), ScreenState::Off);
    let fx = b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 1), 1_200);
    assert_eq!(b.screen.state(), ScreenState::On);
    assert!(!fx.iter().any(|e| matches!(e, Effect::Sleep(_))), "{fx:?}");
}

#[test]
fn only_the_power_key_wakes_from_sleep_a_touch_or_other_key_does_nothing() {
    // owner decision 2026-11-26 (reaffirmed): Sleep wakes on the power key only, matching the
    // original spec. A touch or any other key must leave the screen off and produce no effects
    // at all while sleeping -- it must not even flip the backlight on over a still-frozen session.
    let mut b = brain();
    b.on_event(Role::Key, &key(KEY_POWER, 1), 0);
    let fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 100);
    assert!(fx.contains(&Effect::Sleep(true)), "{fx:?}");
    assert_eq!(b.screen.state(), ScreenState::Off);

    let fx = b.on_event(Role::Touch, &key(0, 1), 200);
    assert!(
        fx.is_empty(),
        "a touch must do nothing while sleeping: {fx:?}"
    );
    assert_eq!(b.screen.state(), ScreenState::Off);

    let fx = b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 1), 300);
    assert!(
        fx.iter()
            .all(|e| !matches!(e, Effect::Backlight(_) | Effect::Sleep(_))),
        "a non-power key must not wake Sleep either: {fx:?}"
    );
    assert_eq!(b.screen.state(), ScreenState::Off);

    // the power key is the only way out
    b.on_event(Role::Key, &key(KEY_POWER, 1), 400);
    let fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 500);
    assert!(fx.contains(&Effect::Sleep(false)), "{fx:?}");
    assert_eq!(b.screen.state(), ScreenState::On);
}

#[test]
fn opening_the_cover_while_asleep_thaws_and_input_is_not_stuck() {
    // /code-review 2026-11-27: `sleeping` was only ever cleared by toggle_sleep (the power key),
    // but the cover, an IPC `screen` command and the power key's own long-press-wakes-for-the-menu
    // path can all light the screen without going through it. Any of those must also thaw, or
    // every subsequent touch/key stays silently swallowed forever even with the screen lit.
    let mut b = brain();
    b.on_event(Role::Key, &key(KEY_POWER, 1), 0);
    b.on_event(Role::Key, &key(KEY_POWER, 0), 100); // enters Sleep
    assert_eq!(b.screen.state(), ScreenState::Off);

    let hall = InputEvent {
        sec: 0,
        usec: 0,
        kind: EV_SW,
        code: 0,
        value: 0, // 0 = open
    };
    let fx = b.on_event(Role::Hall, &hall, 200);
    assert_eq!(
        b.screen.state(),
        ScreenState::On,
        "opening the cover wakes the screen"
    );
    assert!(fx.contains(&Effect::Sleep(false)), "must also thaw: {fx:?}");
    assert!(
        !b.sleeping,
        "sleeping must be cleared once the screen is actually lit, or every later touch/key \
         stays silently swallowed by the arm at line ~205 forever"
    );
}

#[test]
fn a_touch_while_asleep_does_not_leave_the_cpu_profile_stuck_active() {
    // /code-review 2026-11-27: cpu.on_activity() ran unconditionally before the sleeping guard,
    // so a stray touch while actually asleep bumped the CPU profile to Active and it never
    // reverted (the screen never turns on, so tick()'s own screen-transition correction never
    // fires either) -- defeating the Off profile's battery saving for the rest of the sleep.
    let mut b = brain();
    b.on_event(Role::Key, &key(KEY_POWER, 1), 0);
    b.on_event(Role::Key, &key(KEY_POWER, 0), 100); // enters Sleep
    assert_eq!(b.screen.state(), ScreenState::Off);

    let fx = b.on_event(Role::Touch, &key(0, 1), 200);
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::CpuProfile(_))),
        "a stray touch while asleep must not touch the CPU profile either: {fx:?}"
    );
}

#[test]
fn a_dim_screen_also_enters_sleep_not_wakes() {
    // pressing power while merely dim (not fully On) must still be read as "was awake": entering
    // Sleep, not waking from it.
    let mut b = brain();
    b.screen.set_cfg(crate::logic::screen_timeout::Cfg {
        dim_after_s: 1,
        off_after_s: 0,
        ..Default::default()
    });
    tick(&mut b, 1_100);
    assert_eq!(b.screen.state(), ScreenState::Dim);
    b.on_event(Role::Key, &key(KEY_POWER, 1), 2000);
    let fx = b.on_event(Role::Key, &key(KEY_POWER, 0), 2100);
    assert!(fx.contains(&Effect::Sleep(true)), "{fx:?}");
}

#[test]
fn an_idle_screen_does_not_tick_at_the_gesture_rate_forever() {
    // Regression: poll_interval_ms() used to cap every screen-on tick at GESTURE_TICK (40 ms,
    // 25 Hz) even with no finger down and no fling running, so the device never looked idle to
    // itself while lit. The cap must only bind while a gesture is actually in flight.
    let b = brain();
    assert!(!b.gest.active());
    assert_eq!(b.screen.state(), ScreenState::On);
    assert_eq!(
        b.poll_interval_ms(0),
        400,
        "idle, no gesture: power_key's own 400ms, uncapped"
    );
}

#[test]
fn a_held_volume_key_still_ticks_fast_for_its_own_long_press_and_tap_window() {
    // Regression (/code-review, 2026-11-27): the 40ms-tick fix only looked at the touch gesture
    // engine (`gest`), not the volume-key one (`gestures`), so poll_interval_ms() fell back to
    // the power key's 400ms while a volume key was held or within its double-tap window --
    // long-press/multi-tap recognition, which key_gestures::Gestures::tick expects to be called
    // every ~40ms, could fire up to ~360ms late.
    let mut b = brain();
    b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 1), 0);
    assert_eq!(b.poll_interval_ms(10), TOUCH_TICK, "held: must tick fast");
    b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 0), 60); // a short tap: opens the double-tap window
    assert_eq!(
        b.poll_interval_ms(70),
        TOUCH_TICK,
        "inside the tap window: must still tick fast"
    );
}
