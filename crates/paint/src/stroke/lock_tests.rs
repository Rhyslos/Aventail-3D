//! Strokes on a layer whose see-through part is locked (decision 0342).

use super::*;
use crate::flat::{FlatDab, paint_wrapped_dab};

const SIZE: u32 = 64;

/// A layer fading from nothing at the left to fully there at the right,
/// green.
fn fading() -> Image {
    let mut image = Image::new(SIZE).unwrap();
    for y in 0..SIZE {
        for x in 8..SIZE {
            let a = ((x - 8) * 5).min(255) as u8;
            image.set_pixel(x, y, [40, 180, 60, a]);
        }
    }
    image
}

/// `kind` stroked over the middle of [`fading`], locked or not.
fn stroked(kind: BrushKind, flow: f32, locked: bool) -> Image {
    let mut canvas = StrokeCanvas::new(fading());
    canvas.set_laying(Laying::Fine, 3);
    canvas.lock(locked);
    match kind {
        BrushKind::Projection => {
            let picture = Stencil::new(1, 1, vec![220, 30, 30, 255]).unwrap();
            canvas.set_source(Source::Stencil(std::sync::Arc::new(picture)));
        }
        BrushKind::Clone => canvas.set_source(Source::Offset(-20, 0)),
        _ => {}
    }
    let brush = Brush {
        kind,
        flow,
        hardness: 1.0,
        radius: 14.0,
        color: [220, 30, 30, 255],
        hue_shift: 120.0,
        ..Brush::default()
    };
    for i in 0..30 {
        let dab = FlatDab::at(Vec2::new(58.0 - i as f32 * 1.8, 32.0), 14.0);
        paint_wrapped_dab(&mut canvas, &brush, &dab);
    }
    canvas.image().clone()
}

#[test]
fn no_brush_changes_how_much_is_there() {
    let before = fading();
    for kind in BrushKind::ALL {
        if kind == BrushKind::SeamBlend {
            continue;
        }
        let after = stroked(kind, 0.7, true);
        let mut changed = 0;
        for i in 0..SIZE * SIZE {
            let (was, is) = (
                before.pixel(i % SIZE, i / SIZE),
                after.pixel(i % SIZE, i / SIZE),
            );
            assert_eq!(was[3], is[3], "{kind:?} at {i}");
            changed += u32::from(was != is);
        }
        if kind == BrushKind::Erase {
            assert_eq!(changed, 0, "nothing to erase");
        } else if matches!(kind, BrushKind::Paint | BrushKind::Projection) {
            assert!(changed > 200, "{kind:?} {changed}");
        }
        // The tiles that were empty stay without one.
        assert!(after.tile_count() == before.tile_count());
        if !matches!(kind, BrushKind::Blur | BrushKind::HueShift) {
            assert_ne!(stroked(kind, 0.7, false), after, "{kind:?} unlocked");
        }
    }
}

#[test]
fn paint_mixes_as_on_opaque_paint_however_faint_the_layer() {
    let half = stroked(BrushKind::Paint, 0.5, true);
    for x in [12, 20, 40, 58] {
        let [r, g, b, a] = half.pixel(x, 32);
        assert!(a > 0);
        assert!(
            r.abs_diff(130) <= 1 && g.abs_diff(105) <= 1 && b.abs_diff(45) <= 1,
            "{x}: {r} {g} {b}"
        );
    }
    assert_eq!(half.pixel(4, 32), [0; 4], "nothing painted there");
}

#[test]
fn a_locked_stroke_over_nothing_leaves_no_trace() {
    let mut canvas = StrokeCanvas::new(Image::new(SIZE).unwrap());
    canvas.lock(true);
    let brush = Brush::default();
    paint_wrapped_dab(&mut canvas, &brush, &FlatDab::at(Vec2::splat(30.0), 12.0));
    assert!(!canvas.has_changed() && canvas.image().is_empty());
}
