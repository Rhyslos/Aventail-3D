use super::*;
use crate::{Blend, Composite, Image};

fn names(set: &TextureSet) -> String {
    let one = |(path, depth): (LayerPath, usize)| {
        let name = &set.layer(&path).unwrap().name;
        format!("{}{name}", ">".repeat(depth))
    };
    let all: Vec<String> = set.listed(true).into_iter().map(one).collect();
    all.join(" ")
}

/// Top first: D, the group G holding C and B, A.
fn sample() -> TextureSet {
    let mut set = TextureSet::new(64).unwrap();
    let fill = |name: &str, r: u8| Layer::fill(name, [r, 0, 0, 255]);
    set.layers = vec![
        fill("A", 10),
        Layer::group("G", vec![fill("B", 20), fill("C", 30)]),
        fill("D", 40),
    ];
    set
}

fn spot(group: &[usize], index: usize) -> LayerSpot {
    LayerSpot {
        group: group.to_vec(),
        index,
    }
}

#[test]
fn a_layer_goes_to_any_gap_in_and_out_of_groups() {
    for (from, to, at, order) in [
        // Among its own.
        (vec![0], spot(&[], 3), vec![2], "A D G >C >B"),
        (vec![2], spot(&[], 0), vec![0], "G >C >B A D"),
        // Into the group, from under it (whose number then falls) and
        // from over it.
        (vec![0], spot(&[1], 0), vec![0, 0], "D G >C >B >A"),
        (vec![0], spot(&[1], 1), vec![0, 1], "D G >C >A >B"),
        (vec![2], spot(&[1], 2), vec![1, 2], "G >D >C >B A"),
        // And out of it.
        (vec![1, 0], spot(&[], 0), vec![0], "D G >C A B"),
        (vec![1, 1], spot(&[], 2), vec![2], "D C G >B A"),
        (vec![1, 1], spot(&[1], 0), vec![1, 0], "D G >B >C A"),
    ] {
        let mut set = sample();
        let name = set.layer(&from).unwrap().name.clone();
        assert!(set.can_move_to(&from, &to));
        assert_eq!(set.move_to(&from, &to), Some(at.clone()), "{order}");
        assert_eq!(names(&set), order);
        assert_eq!(set.layer(&at).unwrap().name, name);
        assert!(set.is_valid());
    }
}

#[test]
fn a_move_that_does_nothing_or_cannot_be_leaves_the_set() {
    let before = sample();
    for (from, to) in [
        // Where it is.
        (vec![0], spot(&[], 0)),
        (vec![0], spot(&[], 1)),
        // Into itself.
        (vec![1], spot(&[1], 0)),
        // Nowhere.
        (vec![0], spot(&[], 9)),
        (vec![0], spot(&[2], 0)),
        (vec![0], spot(&[7], 0)),
        (vec![9], spot(&[], 0)),
        (vec![], spot(&[], 0)),
    ] {
        let mut set = before.clone();
        assert!(!set.can_move_to(&from, &to), "{from:?} {to:?}");
        assert_eq!(set.move_to(&from, &to), None);
        assert_eq!(set, before);
    }
}

#[test]
fn groups_moved_into_groups_stop_at_the_deepest() {
    let mut set = sample();
    // As deep as it goes.
    let mut deep = Layer::group("0", Vec::new());
    for n in 1..MAX_DEPTH {
        deep = Layer::group(format!("{n}"), vec![deep]);
    }
    let shallower = &deep.children().unwrap()[0].children().unwrap()[0];
    set.layers.push(shallower.clone());
    assert!(set.is_valid());
    let into = spot(&[1], 0);
    assert!(set.can_move_to(&[3], &into));
    set.move_to(&[3], &into).unwrap();
    assert!(set.is_valid());
    set.layers.push(deep.children().unwrap()[0].clone());
    assert!(set.is_valid());
    assert!(!set.can_move_to(&[3], &into));
}

/// The painter's review, M1: Up jumped over the group just above.
#[test]
fn up_and_down_step_into_and_out_of_open_groups() {
    let mut set = sample();
    let mut at = vec![0];
    for order in [
        "D G >C >B >A",
        "D G >C >A >B",
        "D G >A >C >B",
        "D A G >C >B",
        "A D G >C >B",
    ] {
        at = set.move_layer(&at, true).unwrap();
        assert_eq!(names(&set), order);
        assert_eq!(set.layer(&at).unwrap().name, "A");
    }
    assert_eq!(set.move_layer(&at, true), None);
    for order in [
        "D A G >C >B",
        "D G >A >C >B",
        "D G >C >A >B",
        "D G >C >B >A",
        "D G >C >B A",
    ] {
        at = set.move_layer(&at, false).unwrap();
        assert_eq!(names(&set), order);
    }
    assert_eq!(set.move_layer(&at, false), None);
    // Past a closed one, whose layers aren't seen.
    set.layers[1].expanded = false;
    assert_eq!(set.move_layer(&at, true), Some(vec![1]));
    assert_eq!(names(&set), "D A G >C >B");
}

/// Any run of moves keeps every layer, once, and gives its path right.
#[test]
fn random_moves_lose_nothing() {
    let mut state = 7u32;
    let mut next = move |n: usize| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as usize % n
    };
    let mut set = sample();
    set.layers.push(Layer::group("H", Vec::new()));
    let all = |set: &TextureSet| {
        let mut names: Vec<String> = (set.listed(true).iter())
            .map(|(p, _)| set.layer(p).unwrap().name.clone())
            .collect();
        names.sort();
        names
    };
    let names = all(&set);
    let mut moved = 0;
    for _ in 0..3000 {
        let paths: Vec<LayerPath> = set.listed(true).into_iter().map(|(p, _)| p).collect();
        let from = paths[next(paths.len())].clone();
        let name = set.layer(&from).unwrap().name.clone();
        let to = if next(3) == 0 {
            let up = next(2) == 0;
            let can = set.can_step(&from, up);
            let to = set.move_layer(&from, up);
            assert_eq!(to.is_some(), can);
            to
        } else {
            let mut group = paths[next(paths.len())].clone();
            group.truncate(next(group.len() + 1));
            set.move_to(&from, &spot(&group, next(4)))
        };
        if let Some(to) = to {
            moved += 1;
            assert_eq!(set.layer(&to).unwrap().name, name);
        }
        assert_eq!(all(&set), names);
        assert!(set.is_valid());
    }
    assert!(moved > 1000, "{moved}");
}

fn shown(set: &TextureSet) -> [u8; 4] {
    Composite::of(set).unwrap().image().pixel(3, 3)
}

#[test]
fn one_layer_shows_alone_in_its_groups() {
    let mut set = sample();
    assert_eq!(shown(&set.only(&[0]).unwrap()), [10, 0, 0, 255]);
    // Hidden, in a hidden group at half strength: it shows, half as much.
    set.layers[1].visible = false;
    set.layers[1].opacity = 0.5;
    set.layer_mut(&[1, 0]).unwrap().visible = false;
    assert!(!set.is_shown(&[1, 0]) && !set.is_shown(&[1, 1]) && set.is_shown(&[0]));
    assert_eq!(shown(&set.only(&[1, 0]).unwrap()), [20, 0, 0, 128]);
    // A group shows its own layers as they are.
    assert_eq!(shown(&set.only(&[1]).unwrap()), [30, 0, 0, 128]);
    assert!(set.only(&[9]).is_none() && set.only(&[]).is_none());
    assert!(set.only(&[0, 0]).is_none());
}

#[test]
fn a_clipped_layer_alone_keeps_to_the_layer_under_it() {
    let mut set = TextureSet::new(64).unwrap();
    let mut under = Image::new(64).unwrap();
    under.set_pixel(3, 3, [0, 200, 0, 255]);
    let mut shade = Layer::fill("Shade", [50, 0, 0, 255]);
    shade.clipped = true;
    shade.blend = Blend::Multiply;
    shade.channels.roughness = Some(crate::ChannelPart::Fill([9, 9, 9, 255]));
    let mut base = Layer::paint("Base", under.clone());
    base.channels.roughness = Some(crate::ChannelPart::Paint(under));
    set.layers = vec![base, Layer::fill("Other", [1, 2, 3, 255]), shade.clone()];
    set.layers.swap(1, 2);
    set.layers.push(Layer::fill("Top", [9, 9, 9, 255]));
    let alone = set.only(&[1]).unwrap();
    let image = Composite::of(&alone).unwrap();
    // Its own colour, none of the green under it, and nothing beside.
    assert_eq!(image.image().pixel(3, 3), [50, 0, 0, 255]);
    assert_eq!(image.image().pixel(9, 9)[3], 0);
    let rough = crate::channel::channel_view(&alone, crate::Channel::Roughness);
    let rough = Composite::of(&rough).unwrap();
    assert_eq!(rough.image().pixel(3, 3), [9, 9, 9, 255]);
    assert_eq!(rough.image().pixel(9, 9)[3], 0);
}
