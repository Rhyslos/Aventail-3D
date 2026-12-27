//! What the Unwrap History panel says and pictures (decision 0346).

use super::*;
use mesh::{CubeParams, Primitive};

#[test]
fn times_and_sizes_are_in_plain_words() {
    for (seconds, words) in [
        (0, "just now"),
        (59, "just now"),
        (60, "1 min ago"),
        (3599, "59 min ago"),
        (3600, "1 hour ago"),
        (7200, "2 hours ago"),
        (86399, "23 hours ago"),
        (86400, "yesterday"),
        (3 * 86400, "3 days ago"),
    ] {
        assert_eq!(ago(seconds), words);
    }
    assert_eq!(size_words(0), "0 KB");
    assert_eq!(size_words(1500), "2 KB");
    assert_eq!(size_words(5 << 20), "5.0 MB");
    let mut version = UvVersion {
        id: 1,
        name: "Before Pack".into(),
        when: Some(100),
        by_hand: false,
        objects: Vec::new(),
        paint: Vec::new(),
    };
    assert_eq!(about(&version, Some(400)), "5 min ago, made by itself");
    // A clock set back is no trouble, nor a version that knows no time.
    assert_eq!(about(&version, Some(50)), "just now, made by itself");
    version.when = None;
    version.by_hand = true;
    assert_eq!(about(&version, Some(400)), "kept by you");
}

#[test]
fn a_small_picture_shows_the_pieces_and_their_paint() {
    let mesh = Arc::new(Primitive::Cube(CubeParams::default()).mesh());
    let count = |picture: &ColorImage, colour: Color32| {
        picture.pixels.iter().filter(|p| **p == colour).count()
    };
    let shapes = [Arc::clone(&mesh)];
    let plain = small_picture(&shapes, None);
    assert_eq!(plain.size, [SMALL as usize; 2]);
    assert!(count(&plain, theme::HISTORY_PIECE) > 500);
    assert!(count(&plain, theme::UV_BORDER) > 50);
    // Paint over the material's colour, only in the pieces.
    let mut red = paint::Image::new(SMALL).unwrap();
    for i in 0..SMALL * SMALL {
        red.set_pixel(i % SMALL, i / SMALL, [255, 0, 0, 255]);
    }
    let painted = small_picture(&shapes, Some((Some(red), [0.5; 3])));
    assert_eq!(
        count(&painted, Color32::from_rgb(255, 0, 0)),
        count(&plain, theme::HISTORY_PIECE)
    );
    // Nothing to draw, and UVs far away, are no trouble.
    assert_eq!(count(&small_picture(&[], None), theme::UV_BORDER), 0);
    let mut far = (*mesh).clone();
    let corners = far.face_layout().1.len();
    assert!(mesh::uvs::set_uvs(
        &mut far,
        vec![glam::Vec2::splat(1e30); corners]
    ));
    small_picture(&[Arc::new(far)], None);
}
