use super::*;
use glam::{Vec2, Vec4};
use matgraph::oklab;

/// Settings with one slider moved.
fn with(change: impl Fn(&mut ColourChange)) -> ColourChange {
    let mut settings = ColourChange::default();
    change(&mut settings);
    settings
}

fn levels(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

/// Colours a painter uses, and the odd ones: greys, the strongest, near
/// black and near white.
fn colours() -> Vec<[u8; 3]> {
    let mut out = vec![
        [0; 3],
        [255; 3],
        [128; 3],
        [1, 0, 0],
        [254, 255, 255],
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 0],
        [150, 88, 46],
        [48, 26, 30],
        [236, 190, 120],
        [110, 124, 146],
        [176, 34, 44],
        [46, 14, 40],
        [52, 100, 176],
        [232, 170, 134],
    ];
    let mut n = 77u32;
    out.extend((0..300).map(|_| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        [(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8]
    }));
    out
}

/// How light a colour looks, and its hue with how strong it is.
fn seen(c: [f32; 3]) -> (f32, Vec2) {
    let [l, a, b] = oklab(c);
    (l, Vec2::new(a, b))
}

/// Every slider at both of its ends, and some at once.
fn extremes() -> Vec<ColourChange> {
    let mut out = Vec::new();
    for n in 0..6 {
        for v in [-1.0, -0.3, 0.3, 1.0] {
            out.push(with(|s| *s.sliders_mut()[n] = v));
        }
    }
    for hue in [-180.0, -40.0, 90.0, 180.0] {
        out.push(with(|s| s.hue = hue));
    }
    out.push(with(|s| {
        s.sliders_mut().into_iter().for_each(|v| *v = 1.0);
        s.hue = 33.0;
        s.run_on = true;
    }));
    out.push(with(|s| {
        s.sliders_mut().into_iter().for_each(|v| *v = -1.0);
        s.near = 1.0;
        s.swaps = vec![
            ColourSwap {
                from: [176, 34, 44],
                to: [52, 100, 176],
            },
            ColourSwap {
                from: [0; 3],
                to: [255; 3],
            },
            ColourSwap {
                from: [255; 3],
                to: [0; 3],
            },
            ColourSwap {
                from: [128; 3],
                to: [255, 0, 0],
            },
        ];
    }));
    out
}

#[test]
fn with_everything_in_the_middle_every_colour_stays_exactly() {
    let settings = ColourChange::default();
    assert!(settings.is_neutral() && settings.is_valid());
    for c in colours() {
        assert_eq!(settings.changed(levels(c)), levels(c));
    }
    // A colour swapped for itself, or how near counts, is nothing either.
    let same = ColourSwap {
        from: [9, 8, 7],
        to: [9, 8, 7],
    };
    let settings = with(|s| {
        s.swaps = vec![same];
        s.near = 1.0;
    });
    assert!(settings.is_neutral());
}

#[test]
fn a_slider_only_just_moved_only_just_changes_a_colour() {
    for n in 0..7 {
        let settings = with(|s| match n {
            6 => s.hue = 0.05,
            n => *s.sliders_mut()[n] = 0.001,
        });
        for c in colours() {
            let c = levels(c);
            let to = settings.changed(c);
            // (By how different they look: in the strongest colours a hair's
            // breadth can be many levels of a channel that hardly shows.)
            let [was, is] = [c, to].map(|c| glam::Vec3::from(oklab(c)));
            assert!(was.distance(is) < 0.006, "{n}: {c:?} became {to:?}");
        }
    }
}

#[test]
fn every_colour_becomes_one_that_can_be_shown() {
    for settings in extremes() {
        assert!(settings.is_valid(), "{settings:?}");
        for c in colours() {
            let to = settings.changed(levels(c));
            assert!(
                to.iter().all(|v| (0.0..=1.0).contains(v)),
                "{settings:?}: {c:?} became {to:?}"
            );
        }
    }
}

#[test]
fn turning_the_hue_leaves_light_and_shade_alone() {
    for hue in [-120.0, 40.0, 180.0] {
        let settings = with(|s| s.hue = hue);
        for c in colours() {
            let (was, _) = seen(levels(c));
            let (is, _) = seen(settings.changed(levels(c)));
            assert!((was - is).abs() < 0.01, "{c:?} at {hue}: {was} became {is}");
        }
    }
}

#[test]
fn lightness_and_contrast_leave_the_hue_alone() {
    for n in [1, 2, 4, 5] {
        for v in [-0.8, 0.8] {
            let settings = with(|s| *s.sliders_mut()[n] = v);
            for c in colours() {
                let (_, was) = seen(levels(c));
                let (_, is) = seen(settings.changed(levels(c)));
                if was.length() < 0.03 || is.length() < 0.01 {
                    continue;
                }
                let turned = was.angle_to(is).abs().to_degrees();
                assert!(turned < 3.0, "{c:?} turned {turned}° by slider {n} at {v}");
            }
        }
    }
}

#[test]
fn no_two_shades_become_one_and_none_change_places() {
    for n in [1, 2, 3, 4, 5] {
        for v in [-1.0, 1.0] {
            let settings = with(|s| *s.sliders_mut()[n] = v);
            let light = |g: u8| seen(settings.changed(levels([g; 3]))).0;
            for g in 0..255 {
                let (a, b) = (light(g), light(g + 1));
                assert!(b > a, "slider {n} at {v}: {g} became {a}, {} {b}", g + 1);
            }
            assert!(light(0) < 0.01 && light(255) > 0.99, "black and white stay");
        }
    }
}

#[test]
fn stronger_colours_stay_apart_and_greys_stay_grey() {
    let strong = with(|s| s.saturation = 1.0);
    for c in colours() {
        let (light, was) = seen(levels(c));
        let (after, is) = seen(strong.changed(levels(c)));
        assert!((light - after).abs() < 0.01);
        assert!(is.length() > was.length() - 0.004, "{c:?}");
    }
    let grey = with(|s| s.saturation = -1.0);
    for c in colours() {
        let [r, g, b] = grey.changed(levels(c));
        assert!((r - g).abs() < 0.003 && (g - b).abs() < 0.003, "{c:?}");
    }
    for settings in [strong, with(|s| s.hue = 90.0)] {
        let [r, g, b] = settings.changed(levels([90; 3]));
        assert!((r - g).abs() < 0.003 && (g - b).abs() < 0.003);
    }
}

#[test]
fn warmth_goes_towards_orange_as_light_as_before() {
    let of = |v: f32| with(|s| s.warmth = v);
    for c in [
        [128, 128, 128],
        [150, 88, 46],
        [110, 124, 146],
        [176, 34, 44],
    ] {
        let (light, was) = seen(levels(c));
        let (warm, to_warm) = seen(of(0.6).changed(levels(c)));
        let (cool, to_cool) = seen(of(-0.6).changed(levels(c)));
        assert!((light - warm).abs() < 0.01 && (light - cool).abs() < 0.01);
        // OKLab's second number is yellow over blue.
        assert!(to_warm.y > was.y && to_cool.y < was.y, "{c:?}");
    }
}

#[test]
fn a_swapped_colour_becomes_the_other_and_takes_its_shades_along() {
    let (red, blue) = ([200, 55, 50], [50, 90, 180]);
    for (from, to) in [
        (red, blue),
        (red, [130; 3]),
        ([130; 3], red),
        ([150, 88, 46], [236, 226, 200]),
        ([255, 0, 0], [0, 0, 255]),
        ([0; 3], [255; 3]),
    ] {
        let settings = with(|s| s.swaps = vec![ColourSwap { from, to }]);
        let is = settings.changed(levels(from)).map(|v| v * 255.0);
        for k in 0..3 {
            let off = (is[k] - f32::from(to[k])).abs();
            assert!(off < 2.0, "{from:?} should be {to:?}, is {is:?}");
        }
    }
    let settings = with(|s| {
        s.swaps = vec![ColourSwap {
            from: red,
            to: blue,
        }]
    });
    // Its shades: blue too, and as far apart in light as they were.
    let mut last = 0.0;
    for shade in [[120, 30, 34], [160, 42, 40], [200, 55, 50], [226, 80, 70]] {
        let (light, colour) = seen(settings.changed(levels(shade)));
        assert!(colour.y < -0.05, "{shade:?} is blue");
        assert!(light > last);
        last = light;
    }
    // Wood, metal and white: exactly as they were.
    for other in [[180, 140, 84], [110, 124, 146], [255; 3], [60, 120, 60]] {
        assert_eq!(
            settings.changed(levels(other)),
            levels_again(other),
            "{other:?}"
        );
    }
    // Nearer takes in less, further more.
    let near = |near: f32, c: [u8; 3]| {
        let settings = ColourChange {
            near,
            ..settings.clone()
        };
        settings.changed(levels(c)) != levels_again(c)
    };
    assert!(!near(0.0, [160, 42, 80]) && near(1.0, [150, 88, 46]));
}

/// A colour there and back through OKLab, which moves it by less than a
/// thousandth of a level.
fn levels_again(c: [u8; 3]) -> [f32; 3] {
    let there = matgraph::from_oklab(oklab(levels(c)));
    // (Read as the sums give it.)
    assert!((0..3).all(|k| (there[k] - levels(c)[k]).abs() < 0.002));
    there
}

#[test]
fn several_swapped_colours_each_become_their_own() {
    let pairs = [
        ([200, 55, 50], [50, 90, 180]),
        ([150, 88, 46], [90, 120, 60]),
        ([110, 124, 146], [190, 150, 60]),
    ];
    let settings = with(|s| {
        s.near = 0.6;
        s.swaps = pairs
            .iter()
            .map(|(from, to)| ColourSwap {
                from: *from,
                to: *to,
            })
            .collect();
    });
    for (from, to) in pairs {
        let is = settings.changed(levels(from)).map(|v| v * 255.0);
        for k in 0..3 {
            assert!(
                (is[k] - f32::from(to[k])).abs() < 4.0,
                "{from:?} should be {to:?}, is {is:?}"
            );
        }
    }
}

#[test]
fn a_run_of_colours_goes_from_dark_to_light() {
    let settings = with(|s| s.run_on = true);
    let run = settings.run;
    assert!(run.is_allowed() && !settings.is_neutral());
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 0.01);
    assert!(near(settings.changed([0.0; 3]), run.colour_at(0.0)));
    assert!(near(settings.changed([1.0; 3]), run.colour_at(1.0)));
    // By how light a colour looks, whatever its hue.
    let (light, _) = seen(levels([176, 34, 44]));
    assert!(near(
        settings.changed(levels([176, 34, 44])),
        run.colour_at(light)
    ));
}

#[test]
fn the_table_gives_what_the_sums_do() {
    for settings in extremes() {
        let table = Table::of(&settings);
        let mut far = 0;
        let mut all = 0.0f32;
        for c in colours() {
            let to = settings.changed(levels(c)).map(|v| v * 255.0);
            let at = c.map(f32::from);
            let read = table.read(Vec4::new(at[0], at[1], at[2], 1.0));
            assert_eq!(read.w, 1.0);
            let off = (0..3).map(|k| (read[k] - to[k]).abs()).fold(0.0, f32::max);
            all += off;
            far += usize::from(off > 6.0);
        }
        let count = colours().len();
        // (Four colours at once with everything near is as wild as it gets.)
        let wild = settings.swaps.len() > 1;
        assert!(wild || far * 20 <= count, "{far} of {count}: {settings:?}");
        assert!(wild || all / (count as f32) < 1.5, "{all}: {settings:?}");
    }
}

#[test]
fn the_table_reads_the_grids_own_colours_and_past_its_ends() {
    let settings = with(|s| s.contrast = 0.5);
    let table = Table::of(&settings);
    for c in [[0u8; 3], [255; 3], [255, 0, 0], [0, 255, 0], [0, 0, 255]] {
        let read = table.read(glam::Vec3::from(c.map(f32::from)).extend(1.0));
        let to = settings.changed(levels(c));
        for k in 0..3 {
            assert!((read[k] - to[k] * 255.0).abs() < 0.01);
        }
    }
    let over = table.read(Vec4::new(300.0, -4.0, 0.0, 1.0));
    assert_eq!(over, table.read(Vec4::new(255.0, 0.0, 0.0, 1.0)));
}

#[test]
fn a_table_is_shared_while_it_is_used_and_no_longer() {
    let change = SharedChange::new(with(|s| s.hue = 30.0));
    let copy = change.clone();
    let table = change.table();
    assert!(Arc::ptr_eq(&table, &copy.table()));
    let weak = Arc::downgrade(&table);
    drop(table);
    assert!(weak.upgrade().is_none(), "nobody holds it any more");
    assert_eq!(change, SharedChange::new(with(|s| s.hue = 30.0)));
    assert_ne!(change, SharedChange::new(ColourChange::default()));
}

#[test]
fn numbers_out_of_range_are_not_valid() {
    let bad: [fn(&mut ColourChange); 6] = [
        |s| s.hue = 181.0,
        |s| s.saturation = -1.1,
        |s| s.warmth = f32::NAN,
        |s| s.near = f32::INFINITY,
        |s| {
            s.swaps = vec![
                ColourSwap {
                    from: [0; 3],
                    to: [1; 3]
                };
                MAX_SWAPS + 1
            ];
        },
        |s| {
            let stop = matgraph::GradientStop {
                at: 2.0,
                colour: [0.0; 3],
            };
            s.run = s.run.with_stop(0, stop);
        },
    ];
    for change in bad {
        assert!(!with(change).is_valid());
    }
}

#[test]
fn every_look_is_a_start_that_can_be_changed_back() {
    let mine = with(|s| {
        s.hue = 90.0;
        s.swaps = vec![ColourSwap {
            from: [1; 3],
            to: [2; 3],
        }];
    });
    for look in ColourLook::ALL {
        let on = look.on(&mine);
        assert!(on.is_valid() && !on.is_neutral(), "{look:?}");
        assert_eq!(on.swaps, mine.swaps, "what was swapped stays");
        assert_eq!(on.hue, 0.0, "the sliders are the look's");
        // Strong enough to see, on wood, and nothing wild.
        let wood = levels([150, 88, 46]);
        let to = look.on(&ColourChange::default()).changed(wood);
        let off = (0..3).map(|k| (to[k] - wood[k]).abs()).fold(0.0, f32::max);
        assert!((0.02..0.4).contains(&off), "{look:?}: {off}");
    }
}

/// How long a table takes, and reading it: `cargo test --release -p paint
/// colour_change_speed -- --ignored --nocapture`.
#[test]
#[ignore = "timing"]
fn colour_change_speed() {
    use std::time::Instant;
    let all = extremes();
    let _ = Table::of(&all[0]);
    for s in all.iter().rev().step_by(5) {
        let start = Instant::now();
        for _ in 0..10 {
            std::hint::black_box(Table::of(s));
        }
        let each = start.elapsed().as_secs_f64() * 100.0;
        let table = Table::of(s);
        let start = Instant::now();
        let mut sum = Vec4::ZERO;
        for i in 0..4_000_000u32 {
            let c = Vec4::new((i % 251) as f32, (i % 239) as f32, (i % 193) as f32, 1.0);
            sum += table.read(c);
        }
        std::hint::black_box(sum);
        println!(
            "a table {each:.1} ms, a texel {:.1} ns",
            start.elapsed().as_secs_f64() * 1e9 / 4e6
        );
    }
}
