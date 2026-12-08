use super::render::fit;
use super::worker::decode_ppm;
use super::*;
use cyore_ui::{Color, Rect};

#[test]
fn state_lines() {
    assert_eq!(parse_state("starting main\n"), CamState::Starting);
    assert_eq!(parse_state("live sub 480x640"), CamState::Live);
    assert_eq!(parse_state("shooting"), CamState::Shooting);
    assert_eq!(parse_state("off"), CamState::Off);
    assert_eq!(parse_state(""), CamState::Off);
    assert_eq!(
        parse_state("error the camera is busy\x07\n"),
        CamState::Error("the camera is busy".into())
    );
    assert_eq!(
        parse_state("error"),
        CamState::Error("the camera failed".into())
    );
}

#[test]
fn shot_lines() {
    assert_eq!(
        parse_shot("ok /root/Pictures/IMG_1.jpg 828276\n"),
        Some(Shot::Saved {
            path: "/root/Pictures/IMG_1.jpg".into(),
            bytes: 828276
        })
    );
    assert_eq!(
        parse_shot("fail /root/Pictures/IMG_1.jpg no JPEG from the camera"),
        Some(Shot::Failed {
            path: "/root/Pictures/IMG_1.jpg".into(),
            why: "no JPEG from the camera".into()
        })
    );
    assert_eq!(parse_shot("ok /x.jpg notanumber"), None);
    assert_eq!(parse_shot("maybe /x.jpg"), None);
    assert_eq!(parse_shot(""), None);
}

#[test]
fn only_the_photo_this_app_asked_for_is_reported() {
    let mut m = CameraModel {
        state: CamState::Live,
        ..Default::default()
    };
    assert!(m.can_shoot());
    m.pending = Some("/root/Pictures/IMG_2.jpg".into());
    assert!(!m.can_shoot());
    // another (older) shot line is not ours
    assert_eq!(m.on_shot("ok /root/Pictures/IMG_1.jpg 10"), None);
    // the helper writes the host path; the name is what matters
    assert_eq!(
        m.on_shot("ok /tmp/root/root/Pictures/IMG_2.jpg 10"),
        Some(("Saved to Pictures: IMG_2.jpg".into(), true))
    );
    assert_eq!(m.last.as_deref(), Some("IMG_2.jpg"));
    // the thumbnail opens the path the core answered (as apps see it), not the helper's host path
    assert_eq!(m.last_path.as_deref(), Some("/root/Pictures/IMG_2.jpg"));
    assert!(m.pending.is_none());
    m.pending = Some("/root/Pictures/IMG_3.jpg".into());
    assert_eq!(
        m.on_shot("fail /root/Pictures/IMG_3.jpg timed out"),
        Some(("Photo failed: timed out".into(), false))
    );
}

#[test]
fn ending_states_drop_the_frame_and_the_pending_photo() {
    let mut m = CameraModel::default();
    assert!(m.on_state("live main 480x640", 0));
    assert!(!m.on_state("live main 480x640", 0), "no change");
    m.frame = cyore_ui::Canvas::new(2, 2, Color { r: 0, g: 0, b: 0 });
    m.pending = Some(String::new());
    assert!(m.on_state("error the camera stopped answering", 0));
    assert!(m.frame.is_none() && m.pending.is_none());
}

/// 3x2 PPM: pixel value = (x, y, 7) so each output pixel tells where it came from.
fn ppm() -> Vec<u8> {
    let mut b = b"P6\n3 2\n255\n".to_vec();
    for y in 0..2u8 {
        for x in 0..3u8 {
            b.extend_from_slice(&[x, y, 7]);
        }
    }
    b
}

fn at(cv: &cyore_ui::Canvas, x: i32, y: i32) -> (u8, u8) {
    let c = cv.pixel(x, y).unwrap();
    (c.r, c.g)
}

#[test]
fn ppm_frames_are_turned_upright() {
    let c = decode_ppm(&ppm(), 0, false).unwrap();
    assert_eq!((c.width(), c.height()), (3, 2));
    assert_eq!(at(&c, 2, 1), (2, 1));
    // 90 clockwise: the source's bottom-left lands top-left, its top-left top-right
    let c = decode_ppm(&ppm(), 90, false).unwrap();
    assert_eq!((c.width(), c.height()), (2, 3));
    assert_eq!(at(&c, 0, 0), (0, 1));
    assert_eq!(at(&c, 1, 0), (0, 0));
    assert_eq!(at(&c, 1, 2), (2, 0));
    // 270 clockwise: the source's top-right lands top-left
    let c = decode_ppm(&ppm(), 270, false).unwrap();
    assert_eq!(at(&c, 0, 0), (2, 0));
    assert_eq!(at(&c, 1, 2), (0, 1));
    let c = decode_ppm(&ppm(), 180, false).unwrap();
    assert_eq!(at(&c, 0, 0), (2, 1));
    // mirrored after turning
    let c = decode_ppm(&ppm(), 90, true).unwrap();
    assert_eq!(at(&c, 0, 0), (0, 0));
    assert_eq!(at(&c, 1, 0), (0, 1));
}

#[test]
fn bad_ppm_is_refused() {
    assert!(decode_ppm(b"P5\n3 2\n255\n......", 0, false).is_none());
    let mut short = ppm();
    short.pop();
    assert!(decode_ppm(&short, 0, false).is_none());
    assert!(decode_ppm(b"P6\n0 2\n255\n", 0, false).is_none());
    assert!(decode_ppm(b"P6\n9999 2\n255\n", 0, false).is_none());
    assert!(decode_ppm(b"P6\n1 1\n65535\n\0\0\0\0\0\0", 0, false).is_none());
}

#[test]
fn frames_fit_inside_the_viewfinder() {
    let r = Rect::new(10, 20, 1000, 600);
    assert_eq!(fit(640, 480, r), Rect::new(110, 20, 800, 600));
    assert_eq!(fit(480, 640, r), Rect::new(285, 20, 450, 600));
    assert_eq!(fit(0, 0, r), r);
}

#[test]
fn frames_follow_the_screen_rotation_and_the_front_one_is_mirrored() {
    use cyore_proto::CameraSensor::{Main, Sub};
    // frames are upright for the panel's natural position
    assert_eq!(rotation(Main, 0), (0, false));
    assert_eq!(rotation(Sub, 0), (0, true));
    // fbmirror at 90 shows panel (x, y) as (y, 799 - x): turn the frame back by 270
    assert_eq!(rotation(Main, 90), (270, false));
    assert_eq!(rotation(Main, 180), (180, false));
    assert_eq!(rotation(Sub, 270), (90, true));
}

#[test]
fn an_old_sessions_ending_does_not_flash_an_error_after_a_start() {
    let mut m = CameraModel {
        state: CamState::Starting,
        fresh_until: 3000,
        ..Default::default()
    };
    assert!(
        !m.on_state("off", 100),
        "the switched-away helper writes off"
    );
    assert!(
        !m.on_state("error the camera is busy", 200),
        "a stale error line"
    );
    assert_eq!(m.state, CamState::Starting);
    assert!(m.on_state("live sub 480x640", 900));
    // once this session spoke, its own ending counts
    assert!(m.on_state("error the camera stopped sending pictures", 1000));
    // and later than the window anything counts
    let mut m = CameraModel {
        state: CamState::Starting,
        fresh_until: 3000,
        ..Default::default()
    };
    assert!(m.on_state("error x", 3000));
}

#[test]
fn the_thumbnail_is_the_frame_at_the_shutter_press() {
    let mut m = CameraModel {
        state: CamState::Live,
        frame: cyore_ui::Canvas::new(480, 640, Color { r: 9, g: 9, b: 9 }),
        ..Default::default()
    };
    m.grab_thumb(144);
    let t = m.shot_thumb.as_ref().unwrap();
    assert_eq!((t.width(), t.height()), (108, 144));
    m.pending = Some("/root/Pictures/IMG_9.jpg".into());
    assert!(m.on_shot("fail /root/Pictures/IMG_9.jpg x").is_some());
    assert!(m.thumb.is_none(), "a failed photo keeps no thumbnail");
}
