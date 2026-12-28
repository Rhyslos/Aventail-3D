use super::*;

const SIZE: u32 = 64;

/// A picture whose texel (`x`, `y`) is `of(x, y)`.
fn image(of: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let pixels: Vec<u8> = (0..SIZE * SIZE)
        .flat_map(|i| of(i % SIZE, i / SIZE))
        .collect();
    Image::from_rgba(SIZE, SIZE, SIZE, &pixels).unwrap()
}

/// `rgb`, thinning out from left to right.
fn soft(rgb: [u8; 3]) -> Image {
    image(|x, _| [rgb[0], rgb[1], rgb[2], (255 - x * 4) as u8])
}

fn flat(rgb: [u8; 3]) -> Image {
    image(|_, _| [rgb[0], rgb[1], rgb[2], 255])
}

fn set(layers: Vec<Layer>) -> TextureSet {
    let mut set = TextureSet::new(SIZE).unwrap();
    set.layers = layers;
    set
}

fn with(mut layer: Layer, blend: Blend, clipped: bool) -> Layer {
    layer.blend = blend;
    layer.clipped = clipped;
    layer
}

/// How far apart what two sets show is, at most, by how much is there.
fn apart(a: &TextureSet, b: &TextureSet) -> i32 {
    let [a, b] = [a, b].map(|s| crate::composite::flatten(&s.layers, SIZE).unwrap());
    let mut out = 0;
    for i in 0..SIZE * SIZE {
        let (p, q) = (a.pixel(i % SIZE, i / SIZE), b.pixel(i % SIZE, i / SIZE));
        let laid = |p: [u8; 4], c: usize| match c {
            3 => i32::from(p[3]),
            _ => i32::from(p[c]) * i32::from(p[3]) / 255,
        };
        out = (0..4)
            .map(|c| (laid(p, c) - laid(q, c)).abs())
            .max()
            .unwrap()
            .max(out);
    }
    out
}

/// The layer at `at` merged down, and how far the picture is from what it
/// was.
fn merge(before: &TextureSet, at: usize) -> (Merged, i32) {
    let merged = before.merged(&[at]).unwrap();
    assert_eq!(merged.path, [at - 1]);
    assert_eq!(merged.set.layers.len(), before.layers.len() - 1);
    let off = apart(before, &merged.set);
    (merged, off)
}

/// The fault found in round 6: a Normal layer merged into one with a blend
/// mode took on that mode, and nothing was said.
#[test]
fn a_plain_layer_into_one_with_a_blend_mode_is_told_of() {
    let base = Layer::paint("Wood", flat([200, 120, 40]));
    let shade = with(
        Layer::paint("Shade", soft([90, 90, 140])),
        Blend::Multiply,
        false,
    );
    let dot = Layer::paint("Dot", soft([20, 220, 60]));
    let three = set(vec![base, shade, dot]);
    let (merged, off) = merge(&three, 2);
    let told = Some(MergeChange::TakesTheBlend(Blend::Multiply));
    assert_eq!(merged.changes, told);
    assert!(off > 20, "{off}");
    assert_eq!(three.clone().merge_down(&[2]), None, "not without asking");
    // The other way about, from the bottom, both merge as they look.
    let mut two = three.clone();
    assert_eq!(two.merge_down(&[1]), Some(vec![0]));
    assert_eq!(two.merge_down(&[1]), Some(vec![0]));
    assert!(apart(&two, &three) <= 3, "{}", apart(&two, &three));
}

/// The other: soft paint clipped to by two layers.
#[test]
fn a_layer_clipped_over_a_merge_onto_soft_paint_is_told_of() {
    let stack = |under: Image| {
        set(vec![
            Layer::paint("Under", under),
            with(
                Layer::paint("Middle", soft([20, 220, 60])),
                Blend::Normal,
                true,
            ),
            with(
                Layer::paint("Top", flat([30, 30, 240])),
                Blend::Normal,
                true,
            ),
        ])
    };
    let (merged, off) = merge(&stack(soft([200, 120, 40])), 1);
    assert_eq!(merged.changes, Some(MergeChange::ClippedOver));
    assert!(off > 5, "{off}");
    let (merged, off) = merge(&stack(flat([200, 120, 40])), 1);
    assert_eq!(merged.changes, None);
    assert!(off <= 2, "{off}");
}

#[test]
fn a_blend_mode_needs_paint_under_all_of_it() {
    let stack = |under: Image| {
        set(vec![
            Layer::paint("Base", flat([200, 200, 90])),
            Layer::paint("Under", under),
            with(
                Layer::paint("Shade", flat([90, 90, 140])),
                Blend::Multiply,
                false,
            ),
        ])
    };
    let (merged, _) = merge(&stack(soft([200, 40, 40])), 2);
    let told = Some(MergeChange::LosesTheBlend(Blend::Multiply));
    assert_eq!(merged.changes, told);
    let (merged, off) = merge(&stack(flat([200, 40, 40])), 2);
    assert_eq!(merged.changes, None);
    assert!(off <= 2, "{off}");
}

#[test]
fn multiplying_and_screening_merge_soft_paint_exactly() {
    for blend in [Blend::Multiply, Blend::Screen] {
        let two = image(|x, y| [(x * 4) as u8, 80, 200, (y * 4) as u8]);
        let three = set(vec![
            Layer::paint("Base", soft([200, 200, 90])),
            with(Layer::paint("One", soft([90, 190, 140])), blend, false),
            with(Layer::paint("Two", two), blend, false),
        ]);
        let (merged, off) = merge(&three, 2);
        assert_eq!(merged.changes, None, "{blend:?}");
        assert!(off <= 3, "{blend:?}: {off}");
        assert_eq!(merged.set.layers[1].blend, blend);
    }
}

#[test]
fn groups_and_layers_clipped_together_merge_too() {
    // Into a group: it becomes one layer that looks as it did.
    let inside = vec![
        Layer::paint("A", soft([200, 10, 10])),
        with(Layer::paint("B", soft([10, 10, 200])), Blend::Add, false),
    ];
    let mut group = Layer::group("Group", inside);
    group.opacity = 0.7;
    let stack = set(vec![
        Layer::paint("Base", flat([90, 90, 90])),
        group,
        Layer::paint("Over", soft([10, 200, 10])),
    ]);
    let (merged, off) = merge(&stack, 2);
    assert_eq!(merged.changes, None);
    assert!(off <= 3, "{off}");
    assert_eq!(merged.set.layers[1].name, "Group");
    assert!(merged.set.layers[1].children().is_none());
    // Two clipped to one solid layer.
    let clipped = |rgb| with(Layer::paint("C", soft(rgb)), Blend::Normal, true);
    let half = image(|x, _| [80, 80, 80, if x < 30 { 255 } else { 0 }]);
    let stack = set(vec![
        Layer::paint("Under", half),
        clipped([200, 0, 0]),
        clipped([0, 200, 0]),
    ]);
    let (merged, off) = merge(&stack, 2);
    assert_eq!(merged.changes, None);
    assert!(off <= 3, "{off}");
    assert!(merged.set.layers[1].clipped);
}

/// Whatever the stack, a merge that says nothing changes is right, and one
/// that says something does is right too.
#[test]
fn any_merge_tells_the_truth() {
    let mut state = 77u32;
    let mut roll = move |n: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) % n
    };
    let (mut same, mut told) = (0, 0);
    for _ in 0..260 {
        let mut layers = Vec::new();
        for i in 0..4 {
            let rgb = [0; 3].map(|_| roll(256) as u8);
            let picture = if roll(3) == 0 { flat(rgb) } else { soft(rgb) };
            let mut layer = Layer::paint(format!("{i}"), picture);
            if roll(2) == 0 {
                layer.blend = Blend::ALL[roll(Blend::ALL.len() as u32) as usize];
            }
            layer.clipped = i > 0 && roll(3) == 0;
            layer.opacity = [1.0, 0.6][roll(2) as usize];
            layer.visible = roll(8) != 0;
            layers.push(layer);
        }
        let before = set(layers);
        for at in 1..4 {
            let (merged, off) = merge(&before, at);
            if merged.changes.is_none() {
                same += 1;
                // (What rounding twice does can be stretched by a blend
                // mode over it.)
                assert!(off <= 8, "{off} at {at} of {:?}", names(&before));
            } else {
                told += 1;
                assert!(off > 3, "{off} at {at} of {:?}", names(&before));
            }
        }
    }
    assert!(same > 100 && told > 100, "{same} {told}");
}

fn names(set: &TextureSet) -> Vec<String> {
    let one = |l: &Layer| format!("{:?} {} {} {}", l.blend, l.clipped, l.opacity, l.visible);
    set.layers.iter().map(one).collect()
}

#[test]
fn what_cant_be_and_what_changes_are_told() {
    let plain = |name: &str| Layer::paint(name, flat([9, 9, 9]));
    let mut two = set(vec![plain("A"), Layer::paint("B", soft([200, 0, 0]))]);
    for nowhere in [&[][..], &[0], &[7], &[0, 1]] {
        assert_eq!(two.merge_stop(nowhere), Some(MergeStop::NothingUnder));
        assert!(two.merged(nowhere).is_err());
    }
    assert_eq!(two.merge_stop(&[1]), None);
    two.layers[0].visible = false;
    let (merged, _) = merge(&two, 1);
    assert_eq!(merged.changes, Some(MergeChange::Hidden));
    // Its paint is there still, once it is shown.
    let mut shown = merged.set.clone();
    shown.layers[0].visible = true;
    let image = crate::composite::flatten(&shown.layers, SIZE).unwrap();
    assert_eq!(image.pixel(63, 5)[3], 255);

    let change = crate::ColourChange {
        saturation: -1.0,
        ..Default::default()
    };
    let warm = Layer::change("Grey", change);
    let red = Layer::paint("Red", flat([200, 40, 40]));
    let half = image_half([40, 40, 200]);
    let three = set(vec![red, Layer::paint("Half", half), warm]);
    let (merged, _) = merge(&three, 2);
    assert_eq!(merged.changes, Some(MergeChange::ChangesLess));
    let mut onto = set(vec![plain("A"), three.layers[2].clone(), plain("B")]);
    onto.layers[2].clipped = false;
    assert_eq!(onto.merge_stop(&[2]), Some(MergeStop::IntoAChange));
}

fn image_half(rgb: [u8; 3]) -> Image {
    image(|x, _| [rgb[0], rgb[1], rgb[2], if x < 32 { 255 } else { 0 }])
}
