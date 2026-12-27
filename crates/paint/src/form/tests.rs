//! Tests for brush forms: which brushes are as they were, how a tip lies,
//! and how dabs vary.

use super::*;
use crate::tip_picture::TipPicture;
use sculpt::alpha::{Made, made};
use std::sync::Arc;

fn dab(angle: f32, seed: u32) -> TipDab {
    TipDab {
        radius: 20.0,
        turn: angle.sin_cos(),
        seed,
        stroke: 3,
        lean: Vec2::ZERO,
        gone: 1.7,
        flipped: false,
    }
}

fn texel(offset: Vec2) -> TipTexel {
    TipTexel {
        offset,
        size: 1.0,
        round: 0.0,
        of_grain: 0.3,
    }
}

/// How much `brush` lays at `offset` in a dab lying `angle`.
fn lays(brush: &Brush, angle: f32, offset: Vec2) -> f32 {
    Stamp::new(brush, dab(angle, 0), 0.0, None, 1.0).lays(&texel(offset), || 0.5)
}

fn square(form: Form) -> Brush {
    Brush {
        tip: Tip::Square,
        hardness: 1.0,
        form,
        ..Brush::default()
    }
}

#[test]
fn a_standard_form_takes_the_way_from_before() {
    for tip in Tip::ALL {
        let brush = Brush {
            tip,
            ..Brush::default()
        };
        let known = !matches!(tip, Tip::Square | Tip::Picture);
        assert_eq!(brush.is_plain(0.0), known, "{tip:?}");
        assert_eq!(brush.has_form(), !known);
        let round = matches!(tip, Tip::Round | Tip::Chalk);
        assert_eq!(brush.is_round(), round);
        assert_eq!(brush.needs_a_way(), !round);
        // A turn matters to all but the round ones.
        assert_eq!(brush.is_plain(0.5), round);
        // Those that waited for a way still do; specks never did.
        let waits = tip.follows_stroke() || !known;
        assert_eq!(brush.waits_for_a_way(), waits, "{tip:?}");
    }
    let formed = |form: Form| Brush {
        form,
        ..Brush::default()
    };
    let flat = Form {
        roundness: 0.5,
        ..Form::default()
    };
    assert!(!formed(flat).is_plain(0.0) && formed(flat).waits_for_a_way());
    let still = Form {
        turns: Turns::Fixed,
        ..flat
    };
    assert!(!formed(still).waits_for_a_way() && formed(still).needs_a_way());
    // Moved dabs need to know which way that is, even round ones.
    let moved = Form {
        vary: Vary {
            place: 0.3,
            ..Vary::default()
        },
        ..Form::default()
    };
    assert!(formed(moved).needs_a_way() && !formed(moved).waits_for_a_way());
    assert!(formed(moved).is_plain(0.0));
}

#[test]
fn a_formed_tip_with_nothing_changed_lays_the_same() {
    // Each old tip through the new way, with the least there is to notice.
    for tip in Tip::ALL.into_iter().take(5) {
        let plain = Brush {
            tip,
            hardness: 0.6,
            ..Brush::default()
        };
        let formed = Brush {
            form: Form {
                roundness: 1.0 - 1e-6,
                grain: Grain {
                    coarse: 1.0,
                    much: 0.5 + 1e-6,
                },
                ..Form::default()
            },
            ..plain
        };
        assert!(!formed.is_plain(0.0));
        for angle in [0.0, 0.9, -2.2] {
            // (Specks never went by the angle, only by the dab's frame.)
            if tip == Tip::Spatter && angle != 0.0 {
                continue;
            }
            for i in 0..400 {
                let offset = Vec2::from_angle(i as f32 * 0.7) * (i as f32 * 0.052);
                let (a, b) = (lays(&plain, angle, offset), lays(&formed, angle, offset));
                assert!((a - b).abs() < 2e-3, "{tip:?} {angle} {offset}: {a} {b}");
            }
        }
    }
}

#[test]
fn a_flat_brush_lies_across_its_stroke() {
    let flat = square(Form {
        roundness: 0.2,
        ..Form::default()
    });
    // Going right, it is 20 up and down and 4 along.
    assert_eq!(lays(&flat, 0.0, Vec2::new(0.0, 18.0)), 1.0);
    assert_eq!(lays(&flat, 0.0, Vec2::new(3.0, 0.0)), 1.0);
    assert_eq!(lays(&flat, 0.0, Vec2::new(5.0, 0.0)), 0.0);
    // Going down, the other way about.
    let down = std::f32::consts::FRAC_PI_2;
    assert_eq!(lays(&flat, down, Vec2::new(18.0, 0.0)), 1.0);
    assert_eq!(lays(&flat, down, Vec2::new(0.0, 5.0)), 0.0);
    // Turned a quarter, along it.
    let along = square(Form {
        angle: 90.0,
        ..flat.form
    });
    assert_eq!(lays(&along, 0.0, Vec2::new(18.0, 0.0)), 1.0);
    // One that doesn't turn lies level whichever way it is told to go.
    let still = square(Form {
        turns: Turns::Fixed,
        ..flat.form
    });
    assert_eq!(lays(&still, 0.0, Vec2::new(18.0, 0.0)), 1.0);
    assert_eq!(lays(&still, 0.0, Vec2::new(0.0, 5.0)), 0.0);
}

#[test]
fn an_angle_turns_anticlockwise_as_seen() {
    // Up and to the right on screen (down is positive) at 45 degrees.
    let turned = square(Form {
        roundness: 0.1,
        angle: 45.0,
        turns: Turns::Fixed,
        ..Form::default()
    });
    assert_eq!(lays(&turned, 0.0, Vec2::new(10.0, -10.0)), 1.0);
    assert_eq!(lays(&turned, 0.0, Vec2::new(10.0, 10.0)), 0.0);
}

#[test]
fn the_other_side_is_a_mirror_image() {
    let brush = square(Form {
        roundness: 0.1,
        angle: 30.0,
        turns: Turns::Fixed,
        ..Form::default()
    });
    let way = 0.0f32;
    let other = TipDab {
        turn: (std::f32::consts::PI - way).sin_cos(),
        flipped: true,
        ..dab(way, 0)
    };
    let other = Stamp::new(&brush, other, 0.0, None, 1.0);
    for i in 0..200 {
        let offset = Vec2::from_angle(i as f32 * 0.7) * (i as f32 * 0.1);
        let there = other.lays(&texel(Vec2::new(-offset.x, offset.y)), || 0.5);
        assert!((lays(&brush, way, offset) - there).abs() < 1e-4);
    }
}

#[test]
fn a_leaning_pen_steers_a_brush_that_goes_with_it() {
    let brush = square(Form {
        roundness: 0.1,
        turns: Turns::Pen,
        ..Form::default()
    });
    assert!(brush.minds_the_lean());
    let leaning = |lean: Vec2, offset: Vec2| {
        let dab = TipDab {
            lean,
            ..dab(0.0, 0)
        };
        Stamp::new(&brush, dab, 0.0, None, 1.0).lays(&texel(offset), || 0.5)
    };
    // Upright, or a mouse: with the stroke, so across it.
    assert_eq!(leaning(Vec2::ZERO, Vec2::new(0.0, 15.0)), 1.0);
    assert_eq!(leaning(Vec2::new(0.05, 0.1), Vec2::new(0.0, 15.0)), 1.0);
    // Leaning across the stroke, its top goes there and it lies along it.
    assert_eq!(leaning(Vec2::new(0.0, 0.6), Vec2::new(15.0, 0.0)), 1.0);
    assert_eq!(leaning(Vec2::new(0.0, 0.6), Vec2::new(0.0, 15.0)), 0.0);
}

#[test]
fn a_brush_flatter_than_a_texel_lays_less_and_has_no_gaps() {
    for tip in [Tip::Round, Tip::Square] {
        let brush = Brush {
            tip,
            hardness: 1.0,
            form: Form {
                roundness: 0.05,
                turns: Turns::Fixed,
                ..Form::default()
            },
            ..Brush::default()
        };
        let stamp = |radius: f32| TipDab {
            radius,
            ..dab(0.0, 0)
        };
        // A twentieth of 6 texels high: 0.6 of one, wherever it lies.
        for shift in [0.0f32, 0.2, 0.5] {
            let stamp = Stamp::new(&brush, stamp(6.0), 0.0, None, 1.0);
            let down: f32 = (-4..=4)
                .map(|i| stamp.lays(&texel(Vec2::new(0.0, i as f32 + shift)), || 0.5))
                .sum();
            assert!((down - 0.6).abs() < 0.1, "{tip:?} {shift}: {down}");
        }
    }
}

#[test]
fn dabs_vary_by_their_number_and_stay_in_range() {
    let all = Vary {
        size: 1.0,
        angle: 1.0,
        place: 2.0,
        strength: 1.0,
        hue: 1.0,
        saturation: 1.0,
        lightness: 1.0,
    };
    let of = |stroke: u32, dab: u32| all.of(BrushKind::Paint, stroke, dab);
    let mut sums = [0.0f32; 7];
    let many = 4000;
    for i in 0..many {
        let v = of(9, i);
        assert_eq!(v, of(9, i), "the same each time");
        assert!((SMALLEST..=1.0).contains(&v.size));
        assert!((0.0..=1.0).contains(&v.strength));
        assert!(v.turn.abs() <= std::f32::consts::PI);
        assert!(v.place.length() <= 4.0 + 1e-3);
        assert!(v.colour.iter().all(|c| (-1.0..=1.0).contains(c)));
        let seen = [
            v.size,
            v.strength,
            v.turn,
            v.place.x,
            v.place.y,
            v.colour[0],
            v.colour[2],
        ];
        for (sum, v) in sums.iter_mut().zip(seen) {
            *sum += v / many as f32;
        }
    }
    // Even on average: none leans to one side.
    for (mean, wanted) in sums.into_iter().zip([0.52, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]) {
        assert!((mean - wanted).abs() < 0.08, "{sums:?}");
    }
    // Another stroke's differ.
    assert!((0..50).any(|i| of(9, i) != of(10, i)));
    // Nothing varied: nothing done.
    assert_eq!(Vary::default().of(BrushKind::Paint, 9, 4), Varied::NOT);
    // A smudge and the seam brush stay on their way.
    for kind in [BrushKind::Smudge, BrushKind::SeamBlend] {
        assert_eq!(all.of(kind, 9, 4).place, Vec2::ZERO);
    }
}

#[test]
fn numbers_out_of_range_are_brought_in() {
    let wild = Form {
        roundness: -3.0,
        angle: 1000.0,
        turns: Turns::Pen,
        vary: Vary::from_array([f32::NAN, 7.0, 7.0, -1.0, 0.5, f32::INFINITY, 0.1]),
        grain: Grain {
            coarse: 90.0,
            much: f32::NAN,
        },
        grow: Some(crate::Grow {
            side: crate::Side::Left,
            lean: 400.0,
            over: f32::NAN,
        }),
    };
    assert!(!wild.is_valid());
    let fine = wild.clamped();
    assert!(fine.is_valid());
    assert_eq!(fine.roundness, Form::FLATTEST);
    assert_eq!(fine.angle, -80.0);
    let grow = fine.grow.unwrap();
    assert_eq!((grow.lean, grow.over), (90.0, 0.25));
    assert_eq!(fine.vary.to_array(), [0.0, 1.0, 2.0, 0.0, 0.5, 0.0, 0.1]);
    assert_eq!((fine.grain.coarse, fine.grain.much), (4.0, 0.5));
    for turns in Turns::ALL {
        assert_eq!(Turns::from_index(turns.index()), Some(turns));
    }
    assert_eq!(Turns::from_index(3), None);
    assert_eq!(turned_to(190.0), -170.0);
    assert_eq!(turned_to(-180.0), -180.0);
    assert_eq!(turned_to(f32::NAN), 0.0);
}

#[test]
fn a_tint_of_nothing_is_the_colour_itself() {
    let c = [128, 158, 74, 200];
    assert_eq!(tinted(c, [0.0; 3]), c.map(f32::from));
    let light = tinted(c, [0.0, 0.0, 0.3]);
    let dark = tinted(c, [0.0, 0.0, -0.3]);
    assert!(light[1] > 158.0 && dark[1] < 158.0);
    assert_eq!(light[3], 200.0);
    let other = tinted(c, [0.5, 0.0, 0.0]);
    assert!((other[0] - 128.0).abs() + (other[1] - 158.0).abs() > 20.0);
}

#[test]
fn grain_goes_from_whole_to_nearly_bare() {
    let much = |tip: Tip, much: f32| {
        let brush = Brush {
            tip,
            hardness: 0.6,
            form: Form {
                grain: Grain { coarse: 1.0, much },
                ..Form::default()
            },
            ..Brush::default()
        };
        let mut sum = 0.0;
        for seed in 1..40u32 {
            let dab = TipDab {
                gone: seed as f32 * 0.3,
                ..dab(0.0, seed)
            };
            let stamp = Stamp::new(&brush, dab, 0.0, None, 1.0);
            for i in 0..300u32 {
                let offset = Vec2::from_angle(i as f32 * 0.7) * (i as f32 * 0.06);
                sum += stamp.lays(&texel(offset), || hash(i, seed));
            }
        }
        sum
    };
    for tip in [Tip::Chalk, Tip::DryBrush] {
        let (none, some, all) = (much(tip, 0.0), much(tip, 0.5), much(tip, 1.0));
        assert!(none > some * 1.03, "{tip:?}: {none} {some} {all}");
        assert!(some > all * 1.5, "{tip:?}: {none} {some} {all}");
        assert!(all > 0.0);
    }
    // Chalk without grain is a round brush.
    let plain = Brush {
        hardness: 0.6,
        ..Brush::default()
    };
    let smooth = Brush {
        tip: Tip::Chalk,
        form: Form {
            grain: Grain {
                coarse: 1.0,
                much: 0.0,
            },
            ..Form::default()
        },
        ..plain
    };
    for d in 0..22 {
        let offset = Vec2::new(d as f32, 0.0);
        assert!((lays(&plain, 0.0, offset) - lays(&smooth, 0.0, offset)).abs() < 1e-5);
    }
}

#[test]
fn an_outline_runs_where_the_paint_ends() {
    let leaf = TipPicture::new(made(Made::Leaf));
    let round = Brush::default();
    assert!(flat_outline(&round, 0.4, None).is_none(), "a circle");
    let flat = |tip: Tip| Brush {
        tip,
        hardness: 1.0,
        form: Form {
            roundness: 0.3,
            angle: 20.0,
            ..Form::default()
        },
        ..Brush::default()
    };
    for (tip, picture) in [
        (Tip::Round, None),
        (Tip::Square, None),
        (Tip::Bristle, None),
        (Tip::Picture, Some(&leaf)),
    ] {
        let brush = flat(tip);
        let line = flat_outline(&brush, 0.4, picture).expect("an outline");
        assert_eq!(line.len(), 1);
        let line = &line[0];
        assert_eq!(line.first(), line.last(), "closed");
        let stamp = Stamp::new(&brush, dab(0.4, 0), 0.0, picture, 1.0);
        for &p in line {
            // Nothing is laid outside it.
            let out = p * 20.0 + p.normalize_or_zero() * 1.6;
            // (A picture's rim is soft, more so where it is flattened.)
            let most = if picture.is_some() { 0.35 } else { 0.05 };
            assert!(stamp.lays(&texel(out), || 0.5) < most, "{tip:?} at {p}");
        }
    }
    // A leaf's reaches as far as the leaf.
    let whole = Brush {
        tip: Tip::Picture,
        ..Brush::default()
    };
    let line = flat_outline(&whole, -std::f32::consts::FRAC_PI_2, Some(&leaf)).unwrap();
    let line = &line[0];
    let top = line.iter().map(|p| -p.y).fold(0.0, f32::max);
    let wide = line.iter().map(|p| p.x).fold(0.0, f32::max);
    assert!((0.85..1.0).contains(&top), "{top}");
    assert!((0.35..0.75).contains(&wide), "{wide}");
}

#[test]
fn a_picture_faces_the_right_way() {
    // Bright at the top right only.
    let alpha = sculpt::Alpha::new(
        4,
        4,
        vec![0, 0, 9, 255, 0, 0, 9, 9, 0, 0, 0, 0, 0, 0, 0, 0],
        "corner",
    );
    let picture = TipPicture::new(Arc::new(alpha.unwrap()));
    let brush = Brush {
        tip: Tip::Picture,
        hardness: 1.0,
        form: Form {
            turns: Turns::Fixed,
            ..Form::default()
        },
        ..Brush::default()
    };
    let at = |brush: &Brush, angle: f32, p: Vec2| {
        Stamp::new(brush, dab(angle, 0), 0.0, Some(&picture), 1.0).lays(&texel(p), || 0.5)
    };
    assert!(at(&brush, 0.0, Vec2::new(15.0, -15.0)) > 0.8, "top right");
    assert!(at(&brush, 0.0, Vec2::new(-15.0, -15.0)) < 0.1);
    assert!(at(&brush, 0.0, Vec2::new(15.0, 15.0)) < 0.1);
    // Going right, the top is on the right, so its right is down.
    let follows = Brush {
        form: Form::default(),
        ..brush
    };
    assert!(at(&follows, 0.0, Vec2::new(15.0, 15.0)) > 0.8);
    // Without its picture it paints round.
    let bare = Stamp::new(&brush, dab(0.0, 0), 0.0, None, 1.0);
    assert_eq!(bare.lays(&texel(Vec2::ZERO), || 0.5), 1.0);
    assert_eq!(bare.lays(&texel(Vec2::new(16.0, 16.0)), || 0.5), 0.0);
}
