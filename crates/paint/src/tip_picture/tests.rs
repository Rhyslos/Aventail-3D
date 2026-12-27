//! Tests for reading a tip's picture enlarged and shrunk.

use super::*;
use sculpt::alpha::{Made, made};

fn of(width: u32, height: u32, values: Vec<u8>) -> TipPicture {
    TipPicture::new(Arc::new(Alpha::new(width, height, values, "test").unwrap()))
}

#[test]
fn an_enlarged_picture_has_no_steps() {
    // A soft slope from black to white, eight pixels across.
    let row: Vec<u8> = (0..8).map(|x| x * 36).collect();
    let picture = of(8, 8, row.repeat(8));
    let level = picture.level(0.0005, 1.0);
    let mut last = picture.read(Vec2::new(-0.8, 0.0), level);
    for i in 1..=1000 {
        let x = -0.8 + 1.6 * i as f32 / 1000.0;
        let v = picture.read(Vec2::new(x, 0.0), level);
        assert!(v >= last - 0.004 && v - last < 0.01, "{x}: {last} to {v}");
        last = v;
    }
}

#[test]
fn a_shrunk_picture_shows_the_average_not_a_pattern() {
    // Black and white pixels by turns: grey from far.
    let n = 256u32;
    let values = (0..n * n)
        .map(|i| {
            if (i % n + i / n).is_multiple_of(2) {
                255
            } else {
                0
            }
        })
        .collect();
    let picture = of(n, n, values);
    let level = picture.level(0.1, 1.0);
    for i in 0..200 {
        let place = Vec2::from_angle(i as f32) * (i as f32 * 0.004);
        let v = picture.read(place, level);
        assert!((v - 0.5).abs() < 0.03, "{place}: {v}");
    }
}

#[test]
fn it_reads_as_the_alpha_does_at_its_own_size() {
    let alpha = made(Made::Leaf);
    let picture = TipPicture::new(Arc::clone(&alpha));
    let level = picture.level(2.0 / alpha.width() as f32, 1.0);
    let mut most: f32 = 0.0;
    for i in 0..2000 {
        let place = Vec2::from_angle(i as f32 * 0.31) * (i as f32 * 0.00045);
        let off = (picture.read(place, level) - alpha.at(place.x, place.y)).abs();
        most = most.max(off);
    }
    assert!(most < 0.25, "{most}");
}

#[test]
fn odd_pictures_are_read_too() {
    let one = of(1, 1, vec![200]);
    assert!((one.read(Vec2::ZERO, one.level(0.1, 1.0)) - 200.0 / 255.0).abs() < 0.01);
    // A wide one lies in the middle of its square (its one row is the third
    // of six).
    let wide = of(6, 1, vec![255; 6]);
    let level = wide.level(0.01, 1.0);
    assert!(wide.read(Vec2::new(0.0, 1.0 / 6.0), level) > 0.8);
    assert!(wide.read(Vec2::new(0.0, 0.7), level) < 0.05);
    assert!(wide.outside(Vec2::new(0.9, 1.0 / 6.0)) < 0.0);
    assert!(wide.outside(Vec2::new(0.0, 0.6)) > 0.0);
    // Broken numbers read something, never crash.
    for v in [f32::NAN, f32::INFINITY, -1e30] {
        let level = wide.level(v, v);
        let _ = wide.read(Vec2::splat(v), level);
        let _ = wide.outside(Vec2::splat(v));
    }
    // A faint picture has an outline all the same.
    let faint = of(8, 8, (0..64).map(|i| u8::from(i == 27) * 3).collect());
    assert!(faint.outside(Vec2::new(0.9, 0.9)) > 0.0);
}
