use super::*;
use cyore_hw::sysfs::CpuPolicy;

fn mt6765_policies() -> Vec<CpuPolicy> {
    vec![
        CpuPolicy {
            name: "policy0".into(),
            cpus: vec![0, 1, 2, 3],
            max_khz: Some(2_001_000),
        },
        CpuPolicy {
            name: "policy4".into(),
            cpus: vec![4, 5, 6, 7],
            max_khz: Some(1_500_000),
        },
    ]
}

#[test]
fn active_wants_every_core_online_and_no_caps() {
    let d = desired(Profile::Active, &mt6765_policies(), 1_200_000);
    assert_eq!(d.online, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(d.offline.is_empty());
    assert_eq!(d.cap, None);
    assert_eq!(d.governor, "schedutil");
    assert_eq!(d.uncap.len(), 2, "both policies uncapped");
}

#[test]
fn idle_keeps_cpu0_and_the_little_cluster_capped() {
    let d = desired(Profile::Idle, &mt6765_policies(), 1_200_000);
    assert_eq!(d.online, vec![0, 4, 5, 6, 7]);
    assert_eq!(d.offline, vec![1, 2, 3]);
    assert_eq!(d.cap, Some(("policy4".into(), 1_200_000)));
    assert_eq!(d.uncap, vec!["policy0".to_string()]);
    assert_eq!(d.governor, "schedutil");
}

#[test]
fn off_keeps_only_cpu0() {
    let d = desired(Profile::Off, &mt6765_policies(), 1_200_000);
    assert_eq!(d.online, vec![0]);
    assert_eq!(d.offline, vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(d.governor, "powersave");
}

#[test]
fn no_policies_is_nothing_to_do_not_a_guess() {
    let d = desired(Profile::Idle, &[], 1_200_000);
    assert!(d.online.is_empty());
    assert!(d.offline.is_empty());
    assert_eq!(d.cap, None);
    assert!(d.uncap.is_empty());
}

#[test]
fn a_single_cluster_device_degrades_to_capped_but_fully_online_in_idle() {
    let one = vec![CpuPolicy {
        name: "policy0".into(),
        cpus: vec![0, 1],
        max_khz: Some(1_800_000),
    }];
    let d = desired(Profile::Idle, &one, 900_000);
    assert_eq!(
        d.online,
        vec![0, 1],
        "the only cluster is also the little one"
    );
    assert!(d.offline.is_empty());
    assert_eq!(d.cap, Some(("policy0".into(), 900_000)));
}

fn cfg() -> Cfg {
    Cfg {
        idle_after_s: 3,
        idle_max_khz: 1_200_000,
        idle_loadavg_max: 1.5,
    }
}

#[test]
fn starts_active() {
    let c = Cpu::new(cfg(), 0);
    assert_eq!(c.profile(), Profile::Active);
}

#[test]
fn idle_after_the_timeout_not_before() {
    let mut c = Cpu::new(cfg(), 0);
    assert!(!c.tick(2_999, None));
    assert_eq!(c.profile(), Profile::Active);
    assert!(c.tick(3_000, None));
    assert_eq!(c.profile(), Profile::Idle);
}

#[test]
fn touch_returns_to_active_from_idle() {
    let mut c = Cpu::new(cfg(), 0);
    c.tick(3_000, None);
    assert_eq!(c.profile(), Profile::Idle);
    assert!(c.on_activity(3_050));
    assert_eq!(c.profile(), Profile::Active);
    // the idle clock restarted from the touch, not from t=0
    assert!(!c.tick(3_050 + 2_999, None));
    assert!(c.tick(3_050 + 3_000, None));
}

#[test]
fn screen_off_forces_off_regardless_of_idle_timer() {
    let mut c = Cpu::new(cfg(), 0);
    assert!(c.on_screen(false, 10));
    assert_eq!(c.profile(), Profile::Off);
    // ticking while off never moves it (on_screen/on_sleep own Off, not tick)
    assert!(!c.tick(999_999, Some(99.0)));
    assert_eq!(c.profile(), Profile::Off);
}

#[test]
fn waking_the_screen_is_activity_not_an_instant_relapse_to_idle() {
    let mut c = Cpu::new(cfg(), 0);
    c.on_screen(false, 0);
    assert!(c.on_screen(true, 5_000));
    assert_eq!(c.profile(), Profile::Active);
    assert!(!c.tick(5_000 + 2_999, None));
    assert!(c.tick(5_000 + 3_000, None));
}

#[test]
fn sleep_is_off_and_waking_from_sleep_is_active() {
    let mut c = Cpu::new(cfg(), 0);
    assert!(c.on_sleep(true, 0));
    assert_eq!(c.profile(), Profile::Off);
    assert!(c.on_sleep(false, 10));
    assert_eq!(c.profile(), Profile::Active);
}

#[test]
fn high_loadavg_prevents_and_exits_idle() {
    let mut c = Cpu::new(cfg(), 0);
    // busy even though nothing was touched: never goes idle
    assert!(!c.tick(10_000, Some(2.0)));
    assert_eq!(c.profile(), Profile::Active);
    // goes idle once it quiets down
    assert!(c.tick(13_000, Some(1.0)));
    assert_eq!(c.profile(), Profile::Idle);
    // and comes back out if load rises again
    assert!(c.tick(13_100, Some(2.0)));
    assert_eq!(c.profile(), Profile::Active);
}

#[test]
fn unreadable_loadavg_is_never_treated_as_busy() {
    let mut c = Cpu::new(cfg(), 0);
    assert!(c.tick(3_000, None));
    assert_eq!(
        c.profile(),
        Profile::Idle,
        "None must not block the idle transition"
    );
}

#[test]
fn reconfiguring_changes_the_next_decision() {
    let mut c = Cpu::new(cfg(), 0);
    c.set_cfg(Cfg {
        idle_after_s: 1,
        ..cfg()
    });
    assert!(c.tick(1_000, None));
    assert_eq!(c.profile(), Profile::Idle);
}

#[test]
fn no_spurious_change_flag_when_the_profile_is_unchanged() {
    let mut c = Cpu::new(cfg(), 0);
    assert!(!c.on_activity(100), "already Active: no change");
    assert!(
        !c.on_screen(true, 200),
        "already on: on_screen(true) still resets activity, but Active->Active is no change"
    );
}
