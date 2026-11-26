use super::*;
use crate::testutil::{put, tmp};

#[test]
fn backlight_roundtrip_and_missing() {
    let r = Root::new(tmp());
    assert_eq!(read_backlight(&r), None);
    put(&r, BACKLIGHT, "120\n");
    assert_eq!(read_backlight(&r), Some(120));
    write_backlight(&r, 999).unwrap();
    assert_eq!(read_backlight(&r), Some(255));
    write_backlight(&r, 0).unwrap();
    assert_eq!(
        read_backlight(&r),
        Some(0),
        "shorter value must not leave trailing digits"
    );
}

#[test]
fn uptime() {
    let r = Root::new(tmp());
    put(&r, "/proc/uptime", "123.45 99.0\n");
    assert_eq!(uptime_s(&r), Some(123.45));
}

#[test]
fn loadavg() {
    let r = Root::new(tmp());
    assert_eq!(loadavg_1m(&r), None);
    put(&r, "/proc/loadavg", "1.75 1.20 0.90 1/367 22964\n");
    assert_eq!(loadavg_1m(&r), Some(1.75));
}

#[test]
fn policies_missing_is_empty_not_a_guess() {
    let r = Root::new(tmp());
    assert!(cpu_policies(&r).is_empty());
}

#[test]
fn policies_read_cpus_and_max_khz() {
    let r = Root::new(tmp());
    put(
        &r,
        "/sys/devices/system/cpu/cpufreq/policy0/related_cpus",
        "0 1 2 3\n",
    );
    put(
        &r,
        "/sys/devices/system/cpu/cpufreq/policy0/cpuinfo_max_freq",
        "2001000\n",
    );
    put(
        &r,
        "/sys/devices/system/cpu/cpufreq/policy4/related_cpus",
        "4 5 6 7\n",
    );
    put(
        &r,
        "/sys/devices/system/cpu/cpufreq/policy4/cpuinfo_max_freq",
        "1500000\n",
    );
    let mut p = cpu_policies(&r);
    p.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].name, "policy0");
    assert_eq!(p[0].cpus, vec![0, 1, 2, 3]);
    assert_eq!(p[0].max_khz, Some(2001000));
    assert_eq!(p[1].name, "policy4");
    assert_eq!(p[1].cpus, vec![4, 5, 6, 7]);
    assert_eq!(p[1].max_khz, Some(1500000));
}

#[test]
fn cpu_online_roundtrip_and_missing() {
    let r = Root::new(tmp());
    assert_eq!(read_cpu_online(&r, 7), None, "no file at all: not a guess");
    put(&r, "/sys/devices/system/cpu/cpu7/online", "1\n");
    assert_eq!(read_cpu_online(&r, 7), Some(true));
    write_cpu_online(&r, 7, false).unwrap();
    assert_eq!(read_cpu_online(&r, 7), Some(false));
    write_cpu_online(&r, 7, true).unwrap();
    assert_eq!(read_cpu_online(&r, 7), Some(true));
}

#[test]
fn cpu0_can_never_be_offlined_even_if_the_file_exists() {
    let r = Root::new(tmp());
    put(&r, "/sys/devices/system/cpu/cpu0/online", "1\n");
    assert!(write_cpu_online(&r, 0, false).is_err());
    assert_eq!(
        read_cpu_online(&r, 0),
        Some(true),
        "the refused write must never have touched the file"
    );
}

#[test]
fn policy_max_khz_roundtrip() {
    let r = Root::new(tmp());
    assert_eq!(read_policy_max_khz(&r, "policy4"), None);
    put(
        &r,
        "/sys/devices/system/cpu/cpufreq/policy4/scaling_max_freq",
        "1500000\n",
    );
    write_policy_max_khz(&r, "policy4", 1200000).unwrap();
    assert_eq!(read_policy_max_khz(&r, "policy4"), Some(1200000));
}
