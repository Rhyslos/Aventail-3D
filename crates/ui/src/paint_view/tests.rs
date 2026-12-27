use super::*;
use paint::laid::{Base, Laid, Paint};
use paint::{Composite, Layer};

impl Composites {
    /// [`Self::update`] on materials of the usual colour.
    fn shown(&mut self, paint: &PaintStore, guides: &Guides) -> Vec<PaintedTexture> {
        self.update(paint, guides, &HashMap::new(), &[])
    }
}

/// The standard material's colour, unpainted, as shown.
const BARE: [u8; 4] = [187, 187, 189, 255];

/// `set` mixed and laid over the standard material's colour afresh.
fn exact(set: &TextureSet) -> Image {
    let mix = Composite::of(set).unwrap();
    let base = Base::of(scene::Material::standard().color);
    let paint = Paint::Colour(mix.image(), &base);
    Laid::of(paint, None).unwrap().image().clone()
}

#[test]
fn keys_are_steady_and_never_zero() {
    assert_eq!(texture_key("Wood"), texture_key("Wood"));
    assert_ne!(texture_key("Wood"), texture_key("Metal"));
    assert_ne!(texture_key(""), 0);
}

#[test]
fn composites_follow_the_store_and_share_unchanged_tiles() {
    let mut image = Image::new(128).unwrap();
    image.set_pixel(0, 0, [255; 4]);
    let mut set = TextureSet::new(128).unwrap();
    set.layers.push(Layer::paint("Paint", image));
    let mut store = PaintStore::default();
    store.put("Wood", Some(Arc::new(set.clone())));
    let mut composites = Composites::default();
    let first = composites.shown(&store, &Guides::default());
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].image.pixel(0, 0), [255; 4]);
    // A change to one tile: the other tiles are the same tiles.
    set.layers[0]
        .image_mut()
        .unwrap()
        .set_pixel(100, 100, [9, 9, 9, 255]);
    store.put("Wood", Some(Arc::new(set)));
    let second = composites.shown(&store, &Guides::default());
    let (a, b) = (&first[0].image, &second[0].image);
    assert!(Arc::ptr_eq(a.tile(0).unwrap(), b.tile(0).unwrap()));
    assert_eq!(b.pixel(100, 100), [9, 9, 9, 255]);
    assert_eq!(b.pixel(50, 100), BARE);
    assert!(second[0].realism.is_none(), "no realism channels");
    // Taken away: gone.
    store.put("Wood", None);
    assert!(composites.shown(&store, &Guides::default()).is_empty());
}

#[test]
fn a_guide_is_laid_over_the_paint_and_follows_it() {
    let mut image = Image::new(128).unwrap();
    image.set_pixel(0, 0, [200, 200, 200, 255]);
    let mut set = TextureSet::new(128).unwrap();
    set.layers.push(Layer::paint("Paint", image));
    let mut store = PaintStore::default();
    store.put("Wood", Some(Arc::new(set.clone())));
    let mut dark = Image::new(128).unwrap();
    dark.set_pixel(0, 0, [100, 100, 100, 255]);
    dark.set_pixel(1, 0, [100, 100, 100, 255]);
    let mut guides = Guides {
        revision: 1,
        ..Guides::default()
    };
    guides.by_material.insert(
        "Wood".into(),
        Guide {
            image: dark,
            opacity: 1.0,
            blend: paint::Blend::Multiply,
        },
    );
    let mut composites = Composites::default();
    let shown = composites.shown(&store, &guides);
    // Multiplied: 200 × 100 / 255.
    assert_eq!(shown[0].image.pixel(0, 0)[0], 78);
    // Unpainted under it: the guide itself, over the material.
    assert_eq!(shown[0].image.pixel(1, 0), [100, 100, 100, 255]);
    // Painting again: the guide stays over the new paint.
    set.layers[0]
        .image_mut()
        .unwrap()
        .set_pixel(0, 0, [255, 255, 255, 255]);
    store.put("Wood", Some(Arc::new(set)));
    let shown = composites.shown(&store, &guides);
    assert_eq!(shown[0].image.pixel(0, 0)[0], 100);
    // No guide: the paint alone.
    let shown = composites.shown(
        &store,
        &Guides {
            revision: 2,
            ..Guides::default()
        },
    );
    assert_eq!(shown[0].image.pixel(0, 0)[0], 255);
}

#[test]
fn realism_channels_are_packed_over_their_standard_values() {
    let mut set = TextureSet::new(128).unwrap();
    set.realism = true;
    let mut metal = Image::new(128).unwrap();
    metal.set_pixel(3, 3, [255, 255, 255, 255]);
    let mut layer = Layer::paint("Steel", Image::new(128).unwrap());
    layer.channels.metal = Some(paint::ChannelPart::Paint(metal));
    set.layers.push(layer);
    let mut store = PaintStore::default();
    store.put("Steel", Some(Arc::new(set.clone())));
    let mut composites = Composites::default();
    let shown = composites.shown(&store, &Guides::default());
    let maps = shown[0].realism.as_ref().unwrap();
    assert_eq!(maps.surface.pixel(3, 3), [204, 255, 128, 255]);
    assert_eq!(maps.surface.pixel(0, 0), [204, 0, 128, 255]);
    assert_eq!(maps.glow.pixel(0, 0), [0, 0, 0, 255], "no light");
    // A change to one tile: the others are shared.
    if let Some(paint::ChannelPart::Paint(image)) = &mut set.layers[0].channels.metal {
        image.set_pixel(100, 100, [128, 128, 128, 255]);
    }
    store.put("Steel", Some(Arc::new(set)));
    let again = composites.shown(&store, &Guides::default());
    let after = again[0].realism.as_ref().unwrap();
    assert!(Arc::ptr_eq(
        maps.surface.tile(0).unwrap(),
        after.surface.tile(0).unwrap()
    ));
    assert_eq!(after.surface.pixel(100, 100)[1], 128);
}

/// A set of `count` layers, `size` pixels across, each with a picture
/// all over in a colour of its own, half see-through.
fn heavy(size: u32, count: u8) -> TextureSet {
    let mut set = TextureSet::new(size).unwrap();
    for i in 0..count {
        let mut image = Image::new(size).unwrap();
        for index in 0..image.tile_count() {
            let colour = [i * 30, (index % 200) as u8, 200 - i * 20, 128];
            let tile = colour.iter().copied().cycle().take(paint::TILE_BYTES);
            image.set_tile(index, Some(Arc::new(tile.collect())));
        }
        set.layers.push(Layer::paint("Paint", image));
    }
    set
}

/// Frames until the whole textures are mixed.
fn settle(composites: &mut Composites, store: &PaintStore, guides: &Guides) -> Vec<u32> {
    let mut sizes = Vec::new();
    let start = Instant::now();
    while composites.busy() {
        assert!(start.elapsed().as_secs() < 120, "never mixed");
        std::thread::sleep(Duration::from_millis(2));
        if composites.collect() {
            let shown = composites.shown(store, guides);
            sizes.push(shown[0].image.size());
        }
    }
    sizes
}

#[test]
fn a_big_change_shows_small_at_once_and_exactly_soon_after() {
    let mut composites = Composites {
        at_once: AT_ONCE,
        ..Composites::default()
    };
    let mut set = heavy(2048, 6);
    set.realism = true;
    set.layers[1].channels.metal = Some(paint::ChannelPart::Fill([255, 255, 255, 200]));
    let mut store = PaintStore::default();
    let guides = Guides::default();
    store.put("Wood", Some(Arc::new(set.clone())));
    // Opened: small first, then whole.
    let shown = composites.shown(&store, &guides);
    assert_eq!(shown[0].image.size(), 512);
    assert_eq!(shown[0].realism.as_ref().unwrap().surface.size(), 512);
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
    let small = shown[0].image.pixel(100, 100);
    assert!(near(small, exact(&set).pixel(400, 400)), "the same colours");
    assert_eq!(settle(&mut composites, &store, &guides), [2048]);
    // Dragged: each step shows small, whatever is under way.
    for step in 1..8u8 {
        set.layers[0].opacity = 1.0 - f32::from(step) * 0.1;
        store.put("Wood", Some(Arc::new(set.clone())));
        let shown = composites.shown(&store, &guides);
        assert_eq!(shown[0].image.size(), 512);
        let small = shown[0].image.pixel(9, 500);
        assert!(near(small, exact(&set).pixel(36, 2000)), "step {step}");
        if step % 3 == 0 {
            std::thread::sleep(LEFT_ALONE);
        }
        composites.collect();
    }
    settle(&mut composites, &store, &guides);
    let shown = composites.shown(&store, &guides);
    assert!(shown[0].image == exact(&set), "exactly, in the end");
    let maps = shown[0].realism.as_ref().unwrap();
    let mut afresh = Composites::default();
    let same = afresh.shown(&store, &guides);
    assert!(*maps == *same[0].realism.as_ref().unwrap());
    // A stroke is mixed whole, at once.
    let image = set.layers[2].image_mut().unwrap();
    image.set_pixel(7, 7, [1, 2, 3, 255]);
    store.put("Wood", Some(Arc::new(set.clone())));
    let shown = composites.shown(&store, &guides);
    assert!(!composites.busy());
    assert!(shown[0].image == exact(&set));
}

/// A stroke too big to mix in one frame shows where it is mixed already:
/// never the whole painting small and soft for a moment (R8).
#[test]
fn a_big_stroke_shows_in_parts_and_never_small() {
    let mut composites = Composites::default();
    let mut store = PaintStore::default();
    let guides = Guides::default();
    let mut set = heavy(2048, 8);
    store.put("Wood", Some(Arc::new(set.clone())));
    composites.shown(&store, &guides);
    composites.at_once = 1;
    // Nearly half of its tiles, on the lowest layer painted.
    let image = (set.layers.iter_mut()).find_map(|l| l.image_mut()).unwrap();
    for index in 0..500 {
        let tile = [9, 200, 90, 180].repeat(paint::TILE_BYTES / 4);
        image.set_tile(index, Some(Arc::new(tile)));
    }
    store.put("Wood", Some(Arc::new(set.clone())));
    let mut shown = composites.shown(&store, &guides);
    for _ in 0..1000 {
        assert_eq!(shown[0].image.size(), 2048);
        if !composites.busy() {
            break;
        }
        assert!(composites.collect(), "asks for the next part");
        shown = composites.shown(&store, &guides);
    }
    assert!(!composites.busy());
    assert!(shown[0].image == exact(&set));
}

#[test]
fn a_guide_lies_over_the_small_copy_too() {
    let mut composites = Composites {
        at_once: 0,
        ..Composites::default()
    };
    let mut store = PaintStore::default();
    store.put("Wood", Some(Arc::new(heavy(1024, 1))));
    let mut dark = Image::new(1024).unwrap();
    for index in 0..dark.tile_count() {
        dark.set_tile(index, Some(Arc::new(vec![255; paint::TILE_BYTES])));
    }
    let mut guides = Guides {
        revision: 1,
        ..Guides::default()
    };
    let guide = Guide {
        image: dark,
        opacity: 1.0,
        blend: paint::Blend::Normal,
    };
    guides.by_material.insert("Wood".into(), guide);
    let shown = composites.shown(&store, &guides);
    assert_eq!(shown[0].image.size(), 512);
    assert_eq!(shown[0].image.pixel(50, 50), [255; 4]);
    settle(&mut composites, &store, &guides);
    let shown = composites.shown(&store, &guides);
    assert_eq!(shown[0].image.size(), 1024);
    assert_eq!(shown[0].image.pixel(50, 50), [255; 4]);
}

#[test]
fn another_colour_or_other_pieces_lay_the_paint_again() {
    let mut composites = Composites {
        at_once: AT_ONCE,
        ..Composites::default()
    };
    let mut store = PaintStore::default();
    let guides = Guides::default();
    let set = heavy(2048, 1);
    store.put("Wood", Some(Arc::new(set.clone())));
    let lies = |colours: &[[f32; 3]], cover: Option<&Arc<Coverage>>| {
        let on = OnShapes {
            colours: colours.to_vec(),
            cover: cover.cloned(),
        };
        HashMap::from([("Wood".to_string(), on)])
    };
    let settle = |composites: &mut Composites, on: &HashMap<String, OnShapes>| {
        let start = Instant::now();
        while composites.busy() {
            assert!(start.elapsed().as_secs() < 120, "never mixed");
            std::thread::sleep(Duration::from_millis(2));
            composites.collect();
            composites.update(&store, &guides, on, &[]);
        }
        composites.update(&store, &guides, on, &[])
    };
    let grey = lies(&[[0.5; 3]], None);
    composites.update(&store, &guides, &grey, &[]);
    let before = settle(&mut composites, &grey);
    // Paint half see-through over the material's colour: a drag of that
    // colour shows small at once, and exactly soon after.
    assert_eq!(before[0].image.pixel(5, 5), [64, 64, 164, 255]);
    let red = lies(&[[1.0, 0.0, 0.0]], None);
    let shown = composites.update(&store, &guides, &red, &[]);
    assert_eq!((shown[0].image.size(), shown[0].key), (512, before[0].key));
    assert_eq!(shown[0].image.pixel(5, 5), [127, 0, 100, 255]);
    let shown = settle(&mut composites, &red);
    assert_eq!(shown[0].image.size(), 2048);
    assert_eq!(shown[0].image.pixel(5, 5), [127, 0, 100, 255]);
    // Two materials of the name, in two colours: a picture each.
    let both = lies(&[[1.0, 0.0, 0.0], [0.5; 3]], None);
    composites.update(&store, &guides, &both, &[]);
    let shown = settle(&mut composites, &both);
    assert_eq!(shown.len(), 2);
    assert_ne!(shown[0].key, shown[1].key);
    assert_eq!(shown[1].colour, [0.5; 3]);
    assert_eq!(shown[1].image.pixel(5, 5), [64, 64, 164, 255]);
    // Pieces that cover some of it: the rest doesn't count.
    let mut cover = Coverage::new(2048);
    cover.add([glam::Vec2::ZERO, glam::Vec2::X, glam::Vec2::Y]);
    let cover = Arc::new(cover);
    let some = lies(&[[1.0, 0.0, 0.0]], Some(&cover));
    let shown = composites.update(&store, &guides, &some, &[]);
    assert_eq!(shown[0].image.pixel(500, 5)[3], 0);
    let shown = settle(&mut composites, &some);
    assert_eq!(shown[0].image.pixel(2000, 9)[3], 0);
    assert_eq!(shown[0].image.pixel(9, 2000)[3], 255);
}

/// The painter's review (R16): paint of deleted objects was mixed for the
/// views for ever.
#[test]
fn paint_no_object_shows_is_neither_mixed_nor_kept() {
    let mut store = PaintStore::default();
    for name in ["Wood", "Gone"] {
        let mut set = TextureSet::new(256).unwrap();
        set.layers
            .push(paint::Layer::fill("Fill", [200, 10, 10, 255]));
        store.put(name, Some(Arc::new(set)));
    }
    let mut composites = Composites::default();
    let guides = Guides::default();
    let on = HashMap::new();
    let all = composites.update(&store, &guides, &on, &[]);
    assert_eq!(all.len(), 2);
    let with_both = composites.memory_size();
    let shown = composites.update(&store, &guides, &on, &["Gone".to_string()]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].material, "Wood");
    assert!(composites.memory_size() < with_both);
    // Back with its object.
    assert_eq!(composites.update(&store, &guides, &on, &[]).len(), 2);
}

/// One layer shown alone, and all of them again: what was mixed is kept,
/// whatever was painted meanwhile.
#[test]
fn all_layers_show_again_from_what_was_mixed() {
    let mut store = PaintStore::default();
    let set = heavy(1024, 6);
    store.put("Wood", Some(Arc::new(set.clone())));
    let mut composites = Composites::default();
    let mut guides = Guides::default();
    let all = composites.shown(&store, &guides)[0].image.clone();
    guides.show_only(Some(("Wood".into(), vec![2])));
    let alone = composites.shown(&store, &guides)[0].image.clone();
    assert!(alone == exact(&set.only(&[2]).unwrap()));
    assert!(alone != all);
    // Another one.
    guides.show_only(Some(("Wood".into(), vec![4])));
    let other = composites.shown(&store, &guides)[0].image.clone();
    assert!(other == exact(&set.only(&[4]).unwrap()));
    // One tile painted on it, and all of them again.
    let mut painted = set.clone();
    painted.layers[4]
        .image_mut()
        .unwrap()
        .set_pixel(1, 1, [9, 9, 9, 255]);
    store.put("Wood", Some(Arc::new(painted.clone())));
    composites.shown(&store, &guides);
    guides.show_only(None);
    let again = composites.shown(&store, &guides)[0].image.clone();
    assert!(again == exact(&painted));
    let kept =
        (all.tiles().iter().zip(again.tiles())).filter(|(a, b)| same_tile(a.as_ref(), b.as_ref()));
    assert_eq!(
        kept.count(),
        all.tile_count() - 1,
        "only that tile was mixed"
    );
    // The material gone meanwhile: nothing is left of it.
    guides.show_only(Some(("Wood".into(), vec![2])));
    composites.shown(&store, &guides);
    store.put("Wood", None);
    composites.shown(&store, &guides);
    composites.shown(&store, &guides);
    assert!(composites.is_empty() && composites.aside.is_none());
}
