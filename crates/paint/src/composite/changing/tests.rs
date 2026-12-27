use crate::{
    Blend, Channel, ChannelPart, ColourChange, ColourSwap, Composite, Content, Image, Layer, Mask,
    TextureSet,
};
use matgraph::oklab;

/// Whole numbers, the same each run.
struct Dice(u32);

impl Dice {
    fn roll(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % n
    }
}

/// A picture of soft, uneven paint, some of it missing.
fn painted(dice: &mut Dice) -> Image {
    let c = [0; 3].map(|_| dice.roll(256));
    let (dx, dy, from) = (dice.roll(4) + 1, dice.roll(4) + 1, dice.roll(120));
    let mut image = Image::new(64).unwrap();
    for y in 0..64 {
        for x in 0..64 {
            let t = x * dx + y * dy;
            let alpha = (t * 3).saturating_sub(from).min(255);
            let c = c.map(|v| ((v + t * 2) % 256) as u8);
            if alpha > 0 {
                image.set_pixel(x, y, [c[0], c[1], c[2], alpha as u8]);
            }
        }
    }
    image
}

fn some_change(dice: &mut Dice) -> ColourChange {
    let mut out = ColourChange::default();
    let part = |dice: &mut Dice| (dice.roll(21) as f32 - 10.0) / 10.0;
    match dice.roll(5) {
        0 => out.hue = part(dice) * 180.0,
        1 => out.lightness = part(dice),
        2 => out.contrast = part(dice),
        3 => out.warmth = part(dice),
        _ => {
            out.swaps = vec![ColourSwap {
                from: [180, 60, 50],
                to: [40, 80, 170],
            }];
        }
    }
    out
}

/// A layer of any kind: `changes` says whether Colour changes are among
/// them.
fn some_layer(dice: &mut Dice, depth: u32, changes: bool) -> Layer {
    let mut layer = match dice.roll(if changes { 7 } else { 4 }) {
        0 | 1 => Layer::paint("Paint", painted(dice)),
        2 => Layer::fill("Fill", [0; 4].map(|_| dice.roll(256) as u8)),
        3 if depth < 2 => {
            let children = (0..dice.roll(4))
                .map(|_| some_layer(dice, depth + 1, changes))
                .collect();
            Layer::group("Group", children)
        }
        3 => Layer::paint("Paint", painted(dice)),
        _ => Layer::change("Change", some_change(dice)),
    };
    layer.visible = dice.roll(6) != 0;
    layer.clipped = dice.roll(3) == 0;
    layer.opacity = [1.0, 1.0, 0.6][dice.roll(3) as usize];
    if dice.roll(3) == 0 {
        layer.blend = Blend::ALL[dice.roll(Blend::ALL.len() as u32) as usize];
    }
    if dice.roll(3) == 0 {
        let mut mask = Mask::new(64, dice.roll(2) == 0).unwrap();
        mask.image = painted(dice);
        mask.inverted = dice.roll(2) == 0;
        layer.mask = Some(mask);
    }
    layer
}

fn some_set(dice: &mut Dice, changes: bool) -> TextureSet {
    let mut set = TextureSet::new(64).unwrap();
    set.layers = (0..dice.roll(7) + 1)
        .map(|_| some_layer(dice, 0, changes))
        .collect();
    set
}

/// The furthest two pictures are apart, where they show something.
fn apart(a: &Image, b: &Image) -> u8 {
    let mut out = 0;
    for y in 0..64 {
        for x in 0..64 {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            let from = if p[3] < 8 { 3 } else { 0 };
            let off = (from..4).map(|k| p[k].abs_diff(q[k])).max().unwrap_or(0);
            out = out.max(off);
        }
    }
    out
}

/// [`apart`] as it is seen: a colour counts by how much of it is there.
fn seen_apart(a: &Image, b: &Image) -> u32 {
    let seen = |p: [u8; 4]| [0, 1, 2, 3].map(|k| if k == 3 { 255 } else { u32::from(p[k]) });
    let mut out = 0;
    for (x, y) in (0..64).flat_map(|y| (0..64).map(move |x| (x, y))) {
        let (p, q) = (a.pixel(x, y), b.pixel(x, y));
        for k in 0..4 {
            let of = |p: [u8; 4]| seen(p)[k] * u32::from(p[3]) / 255;
            out = out.max(of(p).abs_diff(of(q)));
        }
    }
    out
}

fn mixed(set: &TextureSet) -> Image {
    Composite::of(set).unwrap().image().clone()
}

/// A neutral Colour change anywhere, clipped or not, in a group or not,
/// changes nothing at all.
#[test]
fn a_change_in_the_middle_changes_not_a_level() {
    let mut dice = Dice(5);
    for _ in 0..90 {
        let mut set = some_set(&mut dice, true);
        let before = mixed(&set);
        let at = dice.roll(set.layers.len() as u32 + 1) as usize;
        if at == 0 && set.layers[0].clipped {
            // (Clipped to nothing until then.)
            continue;
        }
        // (Between a layer and one clipped to it, an unclipped one would
        // take its place.)
        let mut layer = Layer::change("Nothing", ColourChange::default());
        layer.clipped = at > 0 && set.layers.get(at).is_some_and(|l| l.clipped);
        layer.opacity = 0.7;
        set.layers.insert(at, layer);
        assert_eq!(mixed(&set), before);
    }
}

/// Mixing only what changed gives what mixing afresh does, whatever changed:
/// a change's settings, its place, what it is clipped to, paint under it.
#[test]
fn step_by_step_is_the_same_as_afresh() {
    let mut dice = Dice(11);
    for _ in 0..25 {
        let mut set = some_set(&mut dice, true);
        let mut kept = Composite::of(&set).unwrap();
        for _ in 0..12 {
            let count = set.layers.len() as u32;
            let at = dice.roll(count) as usize;
            match dice.roll(9) {
                0 => set.layers.insert(at, some_layer(&mut dice, 0, true)),
                1 if count > 1 => {
                    set.layers.remove(at);
                }
                2 => set.layers[at].clipped ^= true,
                3 => set.layers[at].visible ^= true,
                4 => set.layers[at].opacity = 0.35,
                5 => set.layers[at].blend = Blend::Multiply,
                6 => {
                    let to = dice.roll(count) as usize;
                    set.layers.swap(at, to);
                }
                7 => {
                    if let Some(image) = set.layers[at].image_mut() {
                        image.set_pixel(9, 9, [200, 10, 10, 255]);
                    }
                }
                _ => {
                    if set.layers[at].colour_change().is_some() {
                        let to = Layer::change("", some_change(&mut dice));
                        set.layers[at].content = to.content;
                    }
                }
            }
            kept.update(&set);
            assert_eq!(kept.image(), &mixed(&set));
        }
    }
}

/// How much is painted never changes, only its colour.
#[test]
fn a_change_never_changes_how_much_is_there() {
    let mut dice = Dice(23);
    for _ in 0..40 {
        let set = some_set(&mut dice, false);
        let before = mixed(&set);
        let mut with = set.clone();
        let mut layer = Layer::change("Change", some_change(&mut dice));
        layer.opacity = 0.8;
        with.layers.push(layer);
        let after = mixed(&with);
        for y in (0..64).step_by(3) {
            for x in 0..64 {
                assert_eq!(before.pixel(x, y)[3], after.pixel(x, y)[3]);
            }
        }
    }
}

fn flat(rgba: [u8; 4]) -> Image {
    let pixels: Vec<u8> = (0..64 * 64).flat_map(|_| rgba).collect();
    Image::from_rgba(64, 64, 64, &pixels).unwrap()
}

/// Paint fading from left to right.
fn fading(c: [u8; 3]) -> Image {
    let mut image = Image::new(64).unwrap();
    for y in 0..64 {
        for x in 0..64 {
            image.set_pixel(x, y, [c[0], c[1], c[2], (x * 4) as u8]);
        }
    }
    image
}

fn grey_out() -> ColourChange {
    ColourChange {
        saturation: -1.0,
        ..ColourChange::default()
    }
}

const RED: [u8; 3] = [190, 40, 40];
const BLUE: [u8; 4] = [40, 80, 190, 255];

/// What a change to grey makes of `c`.
fn grey_of(c: [u8; 3]) -> [f32; 3] {
    let c = c.map(|v| f32::from(v) / 255.0);
    grey_out().changed(c).map(|v| v * 255.0)
}

#[test]
fn a_clipped_change_works_on_its_layer_alone_soft_edge_and_all() {
    let mut set = TextureSet::new(64).unwrap();
    let mut change = Layer::change("Grey", grey_out());
    change.clipped = true;
    set.layers = vec![
        Layer::paint("Under", flat(BLUE)),
        Layer::paint("Red", fading(RED)),
        change,
    ];
    let shown = mixed(&set);
    let grey = grey_of(RED);
    for x in 0..64 {
        let a = (x * 4) as f32 / 255.0;
        let p = shown.pixel(x, 20);
        for k in 0..3 {
            let want = grey[k] * a + f32::from(BLUE[k]) * (1.0 - a);
            assert!((f32::from(p[k]) - want).abs() < 1.6, "{x}: {p:?} {want}");
        }
    }
    // Not clipped, it takes the blue along.
    set.layers[2].clipped = false;
    let p = mixed(&set).pixel(0, 20);
    assert!(p[0].abs_diff(p[2]) <= 1, "{p:?}");
}

#[test]
fn a_change_takes_in_what_is_clipped_under_it_and_not_what_is_over() {
    let mut set = TextureSet::new(64).unwrap();
    let clipped = |mut layer: Layer| {
        layer.clipped = true;
        layer
    };
    let mark = |x: u32| {
        let mut image = Image::new(64).unwrap();
        for y in 0..64 {
            image.set_pixel(x, y, [40, 200, 60, 255]);
        }
        image
    };
    set.layers = vec![
        Layer::paint("Under", flat(BLUE)),
        Layer::paint("Red", flat([190, 40, 40, 255])),
        clipped(Layer::paint("Between", mark(3))),
        clipped(Layer::change("Grey", grey_out())),
        clipped(Layer::paint("Over", mark(9))),
    ];
    let shown = mixed(&set);
    let is_grey = |p: [u8; 4]| p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1;
    assert!(is_grey(shown.pixel(3, 5)) && is_grey(shown.pixel(20, 5)));
    assert_eq!(shown.pixel(9, 5), [40, 200, 60, 255]);
}

#[test]
fn a_layer_with_a_blend_mode_has_its_own_colours_changed() {
    let mut set = TextureSet::new(64).unwrap();
    let mut shadow = Layer::fill("Shadow", [120, 130, 200, 255]);
    shadow.blend = Blend::Multiply;
    let mut change = Layer::change("Grey", grey_out());
    change.clipped = true;
    set.layers = vec![
        Layer::fill("Wood", [150, 88, 46, 255]),
        shadow.clone(),
        change,
    ];
    let shown = mixed(&set).pixel(5, 5);
    // The shadow greyed, then multiplied: the wood keeps its colour.
    let grey = grey_of([120, 130, 200]);
    for k in 0..3 {
        let want = grey[k] * [150.0, 88.0, 46.0][k] / 255.0;
        assert!((f32::from(shown[k]) - want).abs() < 1.6, "{shown:?}");
    }
}

#[test]
fn in_a_group_only_the_group_changes() {
    let mut set = TextureSet::new(64).unwrap();
    let group = vec![
        Layer::paint("Red", fading(RED)),
        Layer::change("Grey", grey_out()),
    ];
    set.layers = vec![Layer::paint("Under", flat(BLUE)), Layer::group("G", group)];
    let inside = mixed(&set);
    assert_eq!(inside.pixel(0, 0), BLUE);
    let p = inside.pixel(63, 0);
    assert!(p[0].abs_diff(p[1]) <= 3, "{p:?}");
    // The same as clipped to it.
    let Some(children) = set.layers[1].children().cloned() else {
        panic!("a group");
    };
    set.layers.truncate(1);
    set.layers.extend(children);
    set.layers[2].clipped = true;
    assert!(apart(&inside, &mixed(&set)) <= 1);
}

#[test]
fn a_mask_and_the_opacity_say_where_and_how_much() {
    let mut set = TextureSet::new(64).unwrap();
    let mut change = Layer::change("Grey", grey_out());
    let mut mask = Mask::new(64, false).unwrap();
    for y in 0..64 {
        for x in 32..64 {
            mask.image.set_pixel(x, y, [255; 4]);
        }
    }
    change.mask = Some(mask);
    set.layers = vec![Layer::paint("Red", flat([190, 40, 40, 255])), change];
    let shown = mixed(&set);
    assert_eq!(shown.pixel(5, 5), [190, 40, 40, 255]);
    let whole = shown.pixel(40, 5);
    assert_eq!(whole[0], whole[1]);
    set.layers[1].opacity = 0.5;
    let half = mixed(&set).pixel(40, 5);
    let between = (u32::from(whole[0]) + 190) / 2;
    assert!(u32::from(half[0]).abs_diff(between) <= 1, "{half:?}");
    // Paint clipped to it shows where it works.
    let mut dot = Layer::fill("Green", [0, 255, 0, 255]);
    dot.clipped = true;
    set.layers[1].opacity = 1.0;
    set.layers.push(dot);
    let shown = mixed(&set);
    assert_eq!(shown.pixel(5, 5), [190, 40, 40, 255]);
    assert_eq!(shown.pixel(40, 5), [0, 255, 0, 255]);
}

#[test]
fn the_realism_channels_never_change() {
    let mut dice = Dice(31);
    for _ in 0..40 {
        let mut set = some_set(&mut dice, false);
        set.realism = true;
        for layer in &mut set.layers {
            if layer.image().is_some() {
                layer.channels.roughness = Some(ChannelPart::Paint(painted(&mut dice)));
                layer.channels.glow = Some(ChannelPart::Paint(painted(&mut dice)));
            }
        }
        let of = |set: &TextureSet, c| mixed(&crate::channel::channel_view(set, c));
        let before = Channel::ALL.map(|c| of(&set, c));
        let mut change = Layer::change("Change", some_change(&mut dice));
        change.clipped = dice.roll(2) == 0 && !set.layers.is_empty();
        set.layers.push(change);
        assert_eq!(Channel::ALL.map(|c| of(&set, c)), before);
    }
}

/// Merging a change down, or anything in a stack with changes, shows what it
/// showed, or can't be done.
#[test]
fn merging_shows_what_it_showed() {
    let mut dice = Dice(47);
    let (mut merged, mut changes) = (0, 0);
    for _ in 0..220 {
        let mut set = some_set(&mut dice, true);
        // (Soft paint in blend modes merges as it always did: nearly.)
        for layer in &mut set.layers {
            if layer.colour_change().is_none() && dice.roll(3) != 0 {
                layer.blend = Blend::Normal;
            }
        }
        for at in 1..set.layers.len() {
            let is_change = set.layers[at].colour_change().is_some();
            let modes = [at, at - 1].map(|n| set.layers[n].blend != Blend::Normal);
            // (Nor do later clipped layers mind soft paint clipped under them.)
            let next_clipped = set.layers.get(at + 1).is_some_and(|l| l.clipped);
            if !is_change && (modes != [false; 2] || next_clipped) {
                continue;
            }
            let before = mixed(&set);
            let mut after = set.clone();
            let quick = set.can_merge_down(&[at]);
            assert_eq!(quick, after.merge_down(&[at]).is_some());
            if !quick {
                continue;
            }
            merged += 1;
            changes += usize::from(is_change);
            assert!(after.layers[at - 1].image().is_some(), "into paint");
            // A merged layer is in whole levels, and a change over it can
            // stretch what that rounds off.
            let over = set.layers[at..].iter().any(|l| l.colour_change().is_some());
            let near = if over { 8 } else { 3 };
            let off = seen_apart(&before, &mixed(&after));
            assert!(off <= near, "{off} at {at}: {:?}", told(&set));
        }
    }
    assert!(merged > 40 && changes > 10, "{merged} {changes}");
}

/// The layers in a few words each.
fn told(set: &TextureSet) -> Vec<String> {
    let one = |l: &Layer| {
        let kind = match &l.content {
            Content::Paint(_) => "paint".to_string(),
            Content::Fill(c) => format!("fill {c:?}"),
            Content::Group(c) => format!("group of {}", c.len()),
            Content::Change(c) => format!("{c:?}"),
        };
        let mask = l.mask.is_some();
        format!(
            "{kind} {:?} {} clipped {} shown {} mask {mask}",
            l.blend, l.opacity, l.clipped, l.visible
        )
    };
    set.layers.iter().map(one).collect()
}

#[test]
fn a_change_merges_into_the_one_layer_it_works_on() {
    let mut set = TextureSet::new(64).unwrap();
    set.layers = vec![
        Layer::paint("A", flat(BLUE)),
        Layer::paint("B", fading(RED)),
        Layer::change("Grey", grey_out()),
    ];
    assert!(!set.can_merge_down(&[2]), "it works on A too");
    set.layers[2].clipped = true;
    assert!(set.can_merge_down(&[2]), "it works on B alone");
    let mut other = set.clone();
    other.layers.remove(0);
    other.layers[1].clipped = false;
    assert!(other.can_merge_down(&[1]), "there is only B");
    // Nothing goes into a change.
    set.layers.push(Layer::paint("C", fading(RED)));
    assert!(!set.can_merge_down(&[3]));
}

#[test]
fn shown_alone_a_change_shows_what_it_changes() {
    let mut set = TextureSet::new(64).unwrap();
    set.layers = vec![
        Layer::paint("A", flat(BLUE)),
        Layer::paint("B", fading(RED)),
        Layer::change("Grey", grey_out()),
        Layer::paint("C", flat([1, 2, 3, 255])),
    ];
    let mut under = set.clone();
    under.layers.truncate(3);
    assert_eq!(mixed(&set.only(&[2]).unwrap()), mixed(&under));
    set.layers[2].clipped = true;
    let mut its = set.clone();
    its.layers = vec![set.layers[1].clone(), set.layers[2].clone()];
    assert_eq!(mixed(&set.only(&[2]).unwrap()), mixed(&its));
}

#[test]
fn a_brushes_colour_is_said_as_it_will_look() {
    let mut set = TextureSet::new(64).unwrap();
    let paint = |name: &str| Layer::paint(name, flat(BLUE));
    let change = |name: &str, clipped| {
        let mut layer = Layer::change(name, grey_out());
        layer.clipped = clipped;
        layer
    };
    set.layers = vec![
        paint("A"),
        change("On A", true),
        paint("B"),
        Layer::group("G", vec![paint("C"), change("In G", false)]),
        change("Over all", false),
        paint("D"),
    ];
    let by = |path: &[usize]| {
        let seen = set.seen_through_changes(path, RED);
        seen.map(|s| s.by).unwrap_or_default()
    };
    assert_eq!(by(&[0]), ["On A", "Over all"]);
    assert_eq!(by(&[2]), ["Over all"]);
    assert_eq!(by(&[3, 0]), ["In G", "Over all"]);
    assert!(by(&[5]).is_empty() && by(&[9]).is_empty());
    let seen = set.seen_through_changes(&[2], RED).unwrap().colour;
    let grey = grey_of(RED);
    assert!((0..3).all(|k| (f32::from(seen[k]) - grey[k]).abs() < 1.0));
    // A grey stays what it is.
    assert!(set.seen_through_changes(&[2], [90; 3]).is_none());
    // It is what is seen: painted, the mix shows it.
    set.layers[2] = Layer::fill("B", [RED[0], RED[1], RED[2], 255]);
    set.layers.truncate(3);
    set.layers.push(change("Over all", false));
    let shown = mixed(&set).pixel(1, 1);
    assert!((0..3).all(|k| shown[k].abs_diff(seen[k]) <= 1));
}

/// A smooth ramp stays smooth: no step in it is much bigger than those
/// beside it (no bands), and no stretch of it goes flat.
#[test]
fn smooth_paint_stays_smooth() {
    let ramp = |t: f32| {
        let (a, b) = ([48.0, 26.0, 30.0], [236.0, 190.0, 120.0]);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
    };
    let mut dice = Dice(3);
    for _ in 0..60 {
        let settings = some_change(&mut dice);
        if settings.is_neutral() || !settings.swaps.is_empty() {
            continue;
        }
        let change = crate::SharedChange::new(settings.clone());
        let table = change.table();
        let light = |i: usize| {
            let c = glam::Vec3::from(ramp(i as f32 / 1000.0)).extend(1.0);
            let to = table.read(c) / 255.0;
            oklab([to.x, to.y, to.z])[0]
        };
        let steps: Vec<f32> = (0..1000).map(|i| light(i + 1) - light(i)).collect();
        for pair in steps.windows(2) {
            assert!(pair[0] > 0.0, "{settings:?}");
            assert!((pair[0] - pair[1]).abs() < 0.0008, "{settings:?}: {pair:?}");
        }
    }
}

/// How long a Colour change takes in a tile, beside a layer of paint:
/// `cargo test --release -p paint change_in_the_mix_speed -- --ignored
/// --nocapture`.
#[test]
#[ignore = "timing"]
fn change_in_the_mix_speed() {
    use std::time::Instant;
    const SIZE: u32 = 2048;
    let grainy = |n: u32, alpha: u8| {
        let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        for i in 0..SIZE * SIZE {
            let (x, y) = (i % SIZE, i / SIZE);
            let mut noise = (x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b)) + n;
            noise = (noise ^ (noise >> 15)).wrapping_mul(0x2c1b_3c6d);
            let v = ((x as f32 * 0.01 + n as f32).sin() * 60.0 + 120.0) as u8 + (noise >> 28) as u8;
            pixels.extend([v, v / 2 + 20, 90 + (noise >> 28) as u8, alpha]);
        }
        Image::from_rgba(SIZE, SIZE, SIZE, &pixels).unwrap()
    };
    let tiles = (SIZE / crate::TILE).pow(2) as f64;
    let mut set = TextureSet::new(SIZE).unwrap();
    set.layers = vec![
        Layer::paint("Base", grainy(0, 255)),
        Layer::paint("Soft", grainy(1, 120)),
    ];
    let time = |set: &TextureSet| {
        let one = || {
            let start = Instant::now();
            std::hint::black_box(Composite::of(set));
            start.elapsed().as_secs_f64() * 1e6 / tiles
        };
        (0..5).map(|_| one()).fold(f64::MAX, f64::min)
    };
    let two = time(&set);
    let mut more = set.clone();
    more.layers.push(Layer::paint("Softer", grainy(2, 90)));
    println!("a layer of paint: {:.1} µs a tile", time(&more) - two);
    let look = crate::ColourLook::Stronger.on(&ColourChange::default());
    let mut with = |what: &str, change: &dyn Fn(&mut Layer)| {
        let mut set = set.clone();
        let mut layer = Layer::change("Change", look.clone());
        change(&mut layer);
        set.layers.push(layer);
        println!("a change{what}: {:.1} µs a tile", time(&set) - two);
    };
    with("", &|_| ());
    with(", clipped", &|l| l.clipped = true);
    with(", masked", &|l| {
        l.mask = Some(Mask {
            image: grainy(3, 200),
            ..Mask::new(SIZE, true).unwrap()
        });
    });
}
