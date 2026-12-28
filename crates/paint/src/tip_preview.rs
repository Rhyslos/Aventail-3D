//! Small pictures of a brush, for its card and the Paint tab: painted with
//! the brush itself, so that they show what it does
//! ([decision 0349](../../../docs/decisions/0349-better-brushes.md)).

use crate::brush::{Brush, BrushKind, Laying};
use crate::flat::{FlatDab, paint_wrapped_dab};
use crate::form::Turns;
use crate::image::Image;
use crate::stroke::StrokeCanvas;
use crate::tip_picture::TipPicture;
use glam::Vec2;
use std::sync::Arc;

/// The stroke number the pictures' brushes vary by.
const NUMBER: u32 = 5;

/// A canvas with room round a picture `wide` pixels across, and where the
/// picture's top left lies on it.
fn canvas(wide: u32, high: u32) -> Option<(StrokeCanvas, Vec2)> {
    let side = (wide.max(high) * 2).next_power_of_two().clamp(16, 2048);
    let mut canvas = StrokeCanvas::new(Image::new(side)?);
    canvas.set_laying(Laying::Fine, NUMBER);
    // In one quarter of it: the grain of a texture that repeats is folded
    // about its middle, which would show. (What lands past an edge comes
    // back in far away.)
    let corner = (Vec2::splat(side as f32 * 0.5) - Vec2::new(wide as f32, high as f32)) * 0.5;
    Some((canvas, corner.max(Vec2::ZERO).floor()))
}

/// The picture on `canvas` from `corner` on, `wide` by `high` pixels (RGBA,
/// row 0 at the top).
fn cut_out(canvas: &StrokeCanvas, corner: Vec2, wide: u32, high: u32) -> Vec<u8> {
    let (left, top) = (corner.x as u32, corner.y as u32);
    (0..high)
        .flat_map(|y| (0..wide).map(move |x| (x + left, y + top)))
        .flat_map(|(x, y)| canvas.image().pixel(x, y))
        .collect()
}

/// `brush` as it paints on a picture: laying its colour on, whatever else it
/// would do.
fn painting(brush: &Brush, radius: f32, side: u32) -> Brush {
    let texel = 1.0 / side as f32;
    Brush {
        kind: BrushKind::Paint,
        radius,
        grain: crate::grain::width(radius * texel, texel) * brush.form.grain.coarse,
        seed: NUMBER,
        ..*brush
    }
}

/// A sample stroke of `brush`, `wide` × `high` pixels: a bend across, on
/// nothing (RGBA, row 0 at the top).
pub fn stroke(
    brush: &Brush,
    picture: Option<&Arc<TipPicture>>,
    (wide, high): (u32, u32),
) -> Vec<u8> {
    let Some((mut canvas, corner)) = canvas(wide, high) else {
        return vec![0; (wide * high * 4) as usize];
    };
    canvas.set_tip(picture.cloned());
    let (w, h) = (wide as f32, high as f32);
    // Smaller for one whose dabs land beside the stroke, so they still show,
    // and larger for one that lays many of them smaller.
    // Growing dabs stand out from it as far as they are long.
    let vary = &brush.form.vary;
    let grows = brush.growing().is_some();
    let radius = match grows {
        true => (h * 0.225).min(w * 0.14),
        false => (h * 0.3).min(w * 0.11) * ((1.0 + 0.7 * vary.size) / (1.0 + vary.place)),
    }
    .max(1.0);
    let brush = painting(brush, radius, canvas.image().size())
        .with_foot(picture.map(std::ops::Deref::deref));
    // Before the stroke, after it and beside it, in its radii.
    let margins = match grows {
        true => [0.5, 2.1, 1.85],
        false => [1.1 + vary.place; 3],
    };
    let [first, end, beside] = margins.map(|m| m * radius);
    let point = |t: f32| {
        corner
            + Vec2::new(
                first + t * (w - first - end),
                h * 0.5 - (t * std::f32::consts::TAU).sin() * (h * 0.5 - beside).max(0.0) * 0.8,
            )
    };
    let lies = |t: f32| {
        let ahead = point((t + 0.01).min(1.0)) - point((t - 0.01).max(0.0));
        (point(t), ahead.to_angle())
    };
    let step = brush.step();
    let mut gaps = crate::Gaps::default().of(&brush);
    let (mut order, mut dabs) = (crate::Order::default(), Vec::new());
    let (mut since, mut before) = (step * gaps.next(), point(0.0));
    const LOOKS: u32 = 600;
    for i in 0..=LOOKS {
        let t = i as f32 / LOOKS as f32;
        let at = point(t);
        since += at.distance(before);
        before = at;
        if since < step * gaps.next() {
            continue;
        }
        since -= step * gaps.next();
        gaps.on();
        order.found(&brush, lies(t), &mut dabs);
    }
    order.end(grows.then(|| lies(1.0)), &mut dabs);
    let (mut gone, mut last) = (0.0f32, None);
    for (seed, ((at, way), sprout)) in dabs.into_iter().enumerate() {
        let place = at.extend(0.0);
        gone = crate::tip::gone_on(gone, last, place, radius);
        last = Some((place, radius));
        let dab = FlatDab {
            angle: if brush.turns() == Turns::Fixed {
                0.0
            } else {
                way
            },
            seed: seed as u32,
            gone,
            sprout,
            ..FlatDab::at(at, radius)
        };
        paint_wrapped_dab(&mut canvas, &brush, &dab);
    }
    cut_out(&canvas, corner, wide, high)
}

/// One dab of `brush`, `side` pixels across, its top where the brush's angle
/// has it with the stroke going up.
pub fn dab(brush: &Brush, picture: Option<&Arc<TipPicture>>, side: u32) -> Vec<u8> {
    let Some((mut canvas, corner)) = canvas(side, side) else {
        return vec![0; (side * side * 4) as usize];
    };
    canvas.set_tip(picture.cloned());
    let radius = side as f32 * 0.46 / brush.spread().min(1.2);
    let mut brush = painting(brush, radius, canvas.image().size());
    brush.form.vary = crate::Vary::default();
    let dab = FlatDab {
        angle: if brush.turns() == Turns::Fixed {
            0.0
        } else {
            -std::f32::consts::FRAC_PI_2
        },
        ..FlatDab::at(corner + side as f32 * 0.5, radius)
    };
    paint_wrapped_dab(&mut canvas, &brush, &dab);
    cut_out(&canvas, corner, side, side)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Form, Grain, Tip, Vary};
    use sculpt::alpha::{Made, made};

    fn shown(pixels: &[u8]) -> usize {
        pixels.chunks_exact(4).filter(|p| p[3] > 8).count()
    }

    #[test]
    fn every_tip_shows_its_stroke_and_its_dab() {
        let leaf = Arc::new(TipPicture::new(made(Made::Leaf)));
        for tip in Tip::ALL {
            for turns in Turns::ALL {
                let brush = Brush {
                    tip,
                    form: Form {
                        turns,
                        ..Form::default()
                    },
                    ..Brush::default()
                };
                let picture = (tip == Tip::Picture).then_some(&leaf);
                let image = stroke(&brush, picture, (96, 40));
                assert_eq!(image.len(), 96 * 40 * 4);
                assert!(shown(&image) > 300, "{tip:?}: {}", shown(&image));
                assert!(shown(&dab(&brush, picture, 40)) > 90, "{tip:?}");
            }
        }
    }

    #[test]
    fn the_picture_shows_what_the_brush_does() {
        let plain = Brush {
            tip: Tip::Square,
            ..Brush::default()
        };
        let of = |form: Form| stroke(&Brush { form, ..plain }, None, (96, 40));
        let first = of(Form::default());
        assert_eq!(first, of(Form::default()), "the same each time");
        let forms = [
            Form {
                roundness: 0.2,
                ..Form::default()
            },
            Form {
                angle: 45.0,
                roundness: 0.3,
                ..Form::default()
            },
            Form {
                vary: Vary {
                    size: 1.0,
                    ..Vary::default()
                },
                ..Form::default()
            },
            Form {
                vary: Vary {
                    hue: 0.5,
                    ..Vary::default()
                },
                ..Form::default()
            },
        ];
        for form in forms {
            assert_ne!(of(form), first, "{form:?}");
        }
        let chalk = |grain: Grain| {
            let brush = Brush {
                tip: Tip::Chalk,
                form: Form {
                    grain,
                    ..Form::default()
                },
                ..Brush::default()
            };
            stroke(&brush, None, (96, 40))
        };
        let none = Grain {
            much: 0.0,
            ..Grain::default()
        };
        assert!(shown(&chalk(none)) > shown(&chalk(Grain::default())));
    }
}
