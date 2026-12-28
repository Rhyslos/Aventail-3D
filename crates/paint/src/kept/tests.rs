//! A painting put away comes back texel for texel, whatever it is made
//! of, and a damaged one is refused.

use super::*;
use crate::channel::ChannelPart;
use crate::set::{Content, Layer, Mask};
use crate::{TILE, set::TextureSet};

/// Paint that says where it is, noisy in some tiles and flat in others.
fn image(size: u32, seed: u32) -> Image {
    let mut out = Image::new(size).unwrap();
    for y in 0..size {
        for x in 0..size {
            let tile = x / TILE + y / TILE * 7 + seed;
            if tile.is_multiple_of(3) {
                continue;
            }
            let n = if tile % 3 == 1 {
                ((x * 7919) ^ (y * 104_729) ^ seed).wrapping_mul(2_654_435_761) >> 24
            } else {
                tile * 9
            };
            out.set_pixel(x, y, [n as u8, (x / 2) as u8, (y / 2) as u8, 200]);
        }
    }
    out
}

/// A set with every kind of image in it: paint, a mask, channels, a group
/// with layers of its own, a fill with a mask.
fn rich(size: u32) -> TextureSet {
    let mut set = TextureSet::new(size).unwrap();
    set.realism = true;
    let mask = |seed| Mask {
        image: image(size, seed),
        white: false,
        inverted: true,
        strokes: Vec::new(),
        smart: None,
        touch: None,
    };
    let mut first = Layer::paint("First", image(size, 0));
    first.mask = Some(mask(1));
    first.channels.roughness = Some(ChannelPart::Paint(image(size, 2)));
    first.channels.height = Some(ChannelPart::Paint(image(size, 3)));
    let mut fill = Layer::fill("Fill", [10, 20, 30, 255]);
    fill.mask = Some(mask(4));
    fill.channels.metal = Some(ChannelPart::Fill([9, 9, 9, 255]));
    let mut inside = Layer::paint("Inside", image(size, 5));
    inside.clipped = true;
    let mut group = Layer::group("Group", vec![fill, inside]);
    group.mask = Some(mask(6));
    set.layers = vec![
        first,
        group,
        Layer::paint("Empty", Image::new(size).unwrap()),
    ];
    assert!(set.is_valid());
    set
}

#[test]
fn it_comes_back_as_it_was() {
    let set = Arc::new(rich(256));
    let kept = KeptPaint::of(Arc::clone(&set));
    assert!(kept.if_packed().is_none(), "keeping it packs nothing");
    assert!(Arc::ptr_eq(&kept.whole().unwrap(), &set), "nor copies");
    let packed = kept.pack(&[]);
    assert!(packed.is_valid());
    assert_eq!(packed.images.len(), image_count(&set));
    assert_eq!(Arc::strong_count(&set), 1, "the whole set was let go");
    assert_eq!(*kept.whole().unwrap(), *set);
    assert_eq!(kept, KeptPaint::of(Arc::clone(&set)));
    assert_ne!(kept, KeptPaint::of(Arc::new(rich(128))));
    // Again, it gives the same.
    assert!(Arc::ptr_eq(&packed, &kept.pack(&[])));
    let read = KeptPaint::from_packed((*packed).clone()).unwrap();
    assert_eq!(*read.whole().unwrap(), *set);
}

#[test]
fn it_takes_less_room_and_shares_what_is_the_same() {
    let set = Arc::new(rich(256));
    let first = KeptPaint::of(Arc::clone(&set));
    let whole: usize = images(&set.layers).iter().map(|i| i.memory_size()).sum();
    let a = first.pack(&[]);
    assert!(
        first.memory_size() < whole,
        "{} of {whole}",
        first.memory_size()
    );
    // One stroke later, only its tile is another.
    let mut later = (*set).clone();
    later.layers[0]
        .image_mut()
        .unwrap()
        .set_pixel(100, 3, [1, 2, 3, 4]);
    let b = KeptPaint::of(Arc::new(later.clone())).pack(&[Arc::clone(&a)]);
    let apart = b
        .tiles()
        .filter(|t| !a.tiles().any(|o| Arc::ptr_eq(o, t)))
        .count();
    assert_eq!(apart, 1);
    assert_eq!(b.whole().unwrap(), later, "sharing changes nothing");
}

#[test]
fn a_small_picture_shows_what_it_was() {
    let mut set = TextureSet::new(1024).unwrap();
    let mut paint = Image::new(1024).unwrap();
    for y in 0..512 {
        for x in 0..1024 {
            paint.set_pixel(x, y, [200, 0, 0, 255]);
        }
    }
    set.layers.push(Layer::paint("Red", paint));
    let small = Packed::of(&set).small.unwrap();
    assert_eq!(small.size(), SMALL);
    assert_eq!(small.pixel(60, 10), [200, 0, 0, 255]);
    assert_eq!(small.pixel(60, 100)[3], 0);
    // The smallest textures and none at all.
    let mut tiny = TextureSet::new(16).unwrap();
    tiny.layers.push(Layer::fill("Fill", [1, 2, 3, 255]));
    assert_eq!(Packed::of(&tiny).small.unwrap().pixel(5, 5), [1, 2, 3, 255]);
    let empty = TextureSet::new(64).unwrap();
    assert!(Packed::of(&empty).small.unwrap().is_empty());
}

#[test]
fn a_damaged_one_is_refused() {
    let good = Packed::of(&rich(128));
    assert!(KeptPaint::from_packed(good.clone()).is_some());
    let refused = |change: &dyn Fn(&mut Packed)| {
        let mut bad = good.clone();
        change(&mut bad);
        assert!(KeptPaint::from_packed(bad).is_none());
    };
    refused(&|p| p.images[0][0].0 = 4);
    refused(&|p| p.images[0][0].0 = p.images[0][1].0);
    refused(&|p| {
        p.images.pop();
    });
    refused(&|p| p.images.push(Vec::new()));
    refused(&|p| p.images[0][0].1 = Arc::new(Vec::new()));
    refused(&|p| p.images[0][0].1 = Arc::new(vec![0; TILE_BYTES + 1]));
    refused(&|p| p.bare.size = 64);
    refused(&|p| p.small = Image::new(64));
    refused(&|p| {
        if let Content::Paint(image) = &mut p.bare.layers[0].content {
            image.set_pixel(0, 0, [1; 4]);
        }
    });
    // Bytes that don't unpack are found when it is looked at.
    let mut bad = good.clone();
    bad.images[0][0].1 = Arc::new(vec![7; 100]);
    let kept = KeptPaint::from_packed(bad).unwrap();
    assert!(kept.whole().is_none());
}
