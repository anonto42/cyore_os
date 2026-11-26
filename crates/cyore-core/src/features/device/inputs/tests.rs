use super::*;

fn put(root: &Root, path: &str, body: &str) {
    let p = root.p(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// The touch controller registers a few seconds after the keys; it must still be picked up
/// (the first release only retried while nothing was open, so touch never worked).
#[test]
fn late_touch_device_is_picked_up() {
    let dir = std::env::temp_dir().join(format!("cyore-inputs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = Root::new(&dir);
    put(&root, "/sys/class/input/input1/name", "mtk-kpd\n");
    put(&root, "/sys/class/input/input1/event1/dev", "13:65\n");
    put(&root, "/dev/input/event1", "");
    let mut i = Inputs::new(&root, "test");
    assert_eq!(i.device_count(), 1);
    put(&root, "/sys/class/input/input7/name", "mtk-tpd\n");
    put(&root, "/sys/class/input/input7/event4/dev", "13:68\n");
    put(&root, "/dev/input/event4", "");
    i.next_discover = Instant::now();
    i.poll(&root);
    assert_eq!(i.device_count(), 2);
    assert!(i.readers.iter().any(|(r, _)| *r == Role::Touch));
    i.next_discover = Instant::now();
    i.poll(&root);
    assert_eq!(i.device_count(), 2, "no duplicate readers");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_usb_mouse_is_not_classified_as_a_key_device() {
    // review 2026-11-26: a mouse's clicks (EV_KEY BTN_LEFT, ...) are not KEY_* codes, so
    // Role::Key would feed them to key_gestures matching nothing, logging "unknown key action"
    // on every click; its EV_REL motion matches no Role at all. This device has no real pointer
    // support to offer one (touch and the on-screen mouse pad are the only pointer input), so
    // an attached USB mouse must be ignored outright, not half-wired through Role::Key.
    assert_eq!(role_of("Generic USB Mouse"), None);
    assert_eq!(role_of("USB Optical Mouse"), None);
    // a real keyboard is unaffected
    assert_eq!(role_of("USB Keyboard"), Some(Role::Key));
}
