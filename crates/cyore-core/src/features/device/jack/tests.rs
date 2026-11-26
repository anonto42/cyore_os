use super::*;

#[test]
fn parse_and_name_round_trip() {
    for k in [JackKind::Headphones, JackKind::HeadsetWithMic] {
        assert_eq!(parse_kind(kind_name(k)), Some(k));
    }
    assert_eq!(parse_kind("none"), None);
    assert_eq!(parse_kind(""), None);
    assert_eq!(parse_kind("garbage"), None);
}

#[test]
fn new_reads_the_persisted_override_and_applies_once() {
    let dir = std::env::temp_dir().join(format!("cyore-jack-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("var/lib/cyore")).unwrap();
    std::fs::write(dir.join("var/lib/cyore/jack-force"), "headset").unwrap();
    let root = Root::new(dir.clone());
    let now = Instant::now();
    let j = Jack::new(&root, now);
    assert_eq!(j.status().forced, Some(JackKind::HeadsetWithMic));
    assert_eq!(j.status().route, Some(JackKind::HeadsetWithMic));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_force_persists_and_clears() {
    let dir = std::env::temp_dir().join(format!("cyore-jack-test2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = Root::new(dir.clone());
    let mut j = Jack::new(&root, Instant::now());
    let st = j.set_force(Some(JackKind::Headphones));
    assert_eq!(st.route, Some(JackKind::Headphones));
    assert_eq!(
        std::fs::read_to_string(dir.join("var/lib/cyore/jack-force")).unwrap(),
        "headphones"
    );
    let st = j.set_force(None);
    assert_eq!(st.route, None);
    assert_eq!(
        std::fs::read_to_string(dir.join("var/lib/cyore/jack-force")).unwrap(),
        "none"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bouncing_switch_does_not_commit_until_it_settles() {
    // owner report 2026-11-27: unplugging headphones did not switch back to the speaker
    // automatically. Root cause: two detection paths read the same hardware switch, and a real
    // plug/unplug motion made them disagree several times in a row before settling -- each
    // disagreement re-applied a route, and whichever one happened to run last did not
    // necessarily match where the switch actually ended up. A reading must now hold for
    // `DEBOUNCE` before it is committed at all.
    let dir = std::env::temp_dir().join(format!("cyore-jack-test4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = Root::new(dir.clone());
    let t0 = Instant::now();
    let mut j = Jack::new(&root, t0);
    j.tick(t0); // consume the startup apply; detected is still None either way

    // settle on plugged in
    j.on_headset_event(true, t0);
    j.tick(t0 + Duration::from_millis(301));
    assert_eq!(j.status().detected, Some(JackKind::Headphones));

    // unplug motion: the switch bounces a few times before truly settling as unplugged
    let t1 = t0 + Duration::from_secs(1);
    j.on_headset_event(false, t1);
    j.tick(t1 + Duration::from_millis(50));
    assert_eq!(
        j.status().detected,
        Some(JackKind::Headphones),
        "still inside the debounce window: must not commit yet"
    );
    j.on_headset_event(true, t1 + Duration::from_millis(100)); // bounce back
    j.tick(t1 + Duration::from_millis(150));
    assert_eq!(j.status().detected, Some(JackKind::Headphones));
    j.on_headset_event(false, t1 + Duration::from_millis(200)); // settles here, for real
    j.tick(t1 + Duration::from_millis(250));
    assert_eq!(
        j.status().detected,
        Some(JackKind::Headphones),
        "the last bounce reset the timer again: still must not commit yet"
    );
    j.tick(t1 + Duration::from_millis(200) + Duration::from_millis(301));
    assert_eq!(
        j.status().detected,
        None,
        "held stable for DEBOUNCE: now it commits, to where it actually settled"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
