use super::*;

fn solid(width: u32, height: u32) -> Sprite {
    Sprite {
        width,
        height,
        pixels: vec![0xff00_00ff; (width * height) as usize],
    }
}

fn clip(left: i32, top: i32, right: i32, bottom: i32) -> Clip {
    Clip {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn clip_limits_scaled_draw() {
    let sprite = solid(2, 2);
    let mut frame = Frame::new(4, 4);
    frame.set_clip(Some(clip(1, 1, 3, 3)));
    frame.draw(&sprite, 0.0, 0.0, 4.0, 4.0);
    assert_eq!(frame.pixels[0], 0);
    assert_eq!(frame.pixels[3], 0);
    assert_eq!(frame.pixels[(4 + 1) as usize], 0xff00_00ff);
    assert_eq!(frame.pixels[(2 * 4 + 2) as usize], 0xff00_00ff);
}

#[test]
fn clip_limits_clear_region() {
    let sprite = solid(2, 2);
    let mut frame = Frame::new(2, 2);
    frame.draw(&sprite, 0.0, 0.0, 2.0, 2.0);
    frame.set_clip(Some(clip(0, 0, 1, 1)));
    frame.clear();
    assert_eq!(frame.pixels[0], 0);
    assert_eq!(frame.pixels[3], 0xff00_00ff);
}

#[test]
fn touches_reports_clip_intersection() {
    let mut frame = Frame::new(8, 8);
    assert!(frame.touches(0.0, 0.0, 8.0, 8.0));
    frame.set_clip(Some(clip(4, 4, 6, 6)));
    assert!(!frame.touches(0.0, 0.0, 4.0, 4.0));
    assert!(frame.touches(3.0, 3.0, 2.0, 2.0));
}
