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
fn any_wake_also_wakes_from_sleep_not_only_the_power_key() {
    // owner report 2026-11-26: a touch (or a key) turning the screen back off->on must also wake
    // Sleep, the same as a power-key press does -- otherwise the backlight would come back on
    // over a session that is still frozen. Safe either way: cyore-sleep wake no-ops when nothing
    // was actually frozen (a plain idle screen-off, not Sleep).
    let mut b = brain();
    b.screen.set_cfg(crate::logic::screen_timeout::Cfg {
        off_after_s: 1,
        dim_after_s: 0,
        ..Default::default()
    });
    tick(&mut b, 1_100);
    assert_eq!(b.screen.state(), ScreenState::Off);
    let fx = b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 1), 1_200);
    assert!(fx.contains(&Effect::Sleep(false)), "{fx:?}");
    assert_eq!(b.screen.state(), ScreenState::On);

    // once already on, the same key does not spuriously wake from Sleep again
    let fx = b.on_event(Role::Key, &key(KEY_VOLUMEDOWN, 0), 1_300);
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::Sleep(_))),
        "no wake happened this time: {fx:?}"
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
        b.poll_interval_ms(),
        400,
        "idle, no gesture: power_key's own 400ms, uncapped"
    );
}
