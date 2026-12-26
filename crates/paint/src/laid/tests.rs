use super::*;
use glam::Vec2;

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32 % n
    }
    fn byte(&mut self) -> u8 {
        self.next(256) as u8
    }
}

/// Noise in some of its tiles.
fn noisy(rng: &mut Rng, size: u32) -> Image {
    let mut image = Image::new(size).unwrap();
    for y in 0..size {
        for x in 0..size {
            if (x / TILE + y / TILE) % 3 != 1 {
                let p = [rng.byte(), rng.byte(), rng.byte(), rng.byte()];
                image.set_pixel(x, y, p);
            }
        }
    }
    image
}

/// A few triangles here and there, some past the square.
fn pieces(rng: &mut Rng, size: u32) -> Arc<Coverage> {
    let mut cover = Coverage::new(size);
    for _ in 0..6 {
        let at = Vec2::new(rng.next(120) as f32, rng.next(120) as f32) / 100.0 - 0.1;
        let mut corner = || at + Vec2::new(rng.next(40) as f32, rng.next(40) as f32) / 100.0;
        cover.add([corner(), corner(), corner()]);
    }
    Arc::new(cover)
}

/// The same, worked out whole and texel by texel.
fn by_hand(paint: Paint<'_>, cover: &Coverage) -> Vec<u8> {
    let size = i64::from(paint.size());
    let at = |x: i64, y: i64| (y.rem_euclid(size) * size + x.rem_euclid(size)) as usize;
    let mut held: Vec<bool> = Vec::new();
    let mut out = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let [r, g, b] = paint.texel(x, y);
            held.push(cover.at(x, y));
            out.extend([r, g, b, u8::from(cover.at(x, y)) * 255]);
        }
    }
    for _ in 0..RINGS {
        let (before, colours) = (held.clone(), out.clone());
        for y in 0..size {
            for x in 0..size {
                let near: Vec<usize> = AROUND
                    .iter()
                    .map(|(dx, dy)| at(x + dx, y + dy))
                    .filter(|i| before[*i])
                    .collect();
                if before[at(x, y)] || near.is_empty() {
                    continue;
                }
                held[at(x, y)] = true;
                for c in 0..3 {
                    let sum: u32 = near.iter().map(|i| u32::from(colours[i * 4 + c])).sum();
                    out[at(x, y) * 4 + c] = (sum / near.len() as u32) as u8;
                }
            }
        }
    }
    out
}

#[test]
fn paint_is_laid_on_and_its_edges_spread_as_by_hand() {
    let mut rng = Rng(5);
    for _ in 0..6 {
        let images = [0; 3].map(|_| noisy(&mut rng, 256));
        let cover = pieces(&mut rng, 256);
        for paint in [
            Paint::Colour(&images[0], &Base::of([0.735, 0.2, 0.0])),
            Paint::Surface(&images[0], &images[1], &images[2]),
            Paint::Glow(&images[0]),
        ] {
            let laid = Laid::of(paint, Some(&cover)).unwrap();
            assert!(
                laid.image().to_rgba() == by_hand(paint, &cover),
                "{paint:?}"
            );
        }
    }
}

#[test]
fn a_change_lays_only_what_it_reaches_and_ends_the_same() {
    let mut rng = Rng(11);
    let mut image = noisy(&mut rng, 512);
    let mut cover = pieces(&mut rng, 512);
    let base = &Base::of([0.5, 0.6, 0.7]);
    let mut laid = Laid::of(Paint::Colour(&image, base), Some(&cover)).unwrap();
    for round in 0..30 {
        let before = laid.image().clone();
        if round % 10 == 9 {
            cover = pieces(&mut rng, 512);
        } else {
            let (x, y) = (rng.next(512), rng.next(512));
            for i in 0..64 {
                let p = [rng.byte(), rng.byte(), rng.byte(), rng.byte()];
                image.set_pixel((x + i % 8).min(511), (y + i / 8).min(511), p);
            }
        }
        let paint = Paint::Colour(&image, base);
        // Stopped part way now and then, and gone on with.
        let left = std::cell::Cell::new(rng.next(2));
        laid.update_while(paint, Some(&cover), &|| left.replace(0) > 0);
        assert!(laid.work_to(paint, Some(&cover), 0) <= 64);
        laid.update_while(paint, Some(&cover), &|| true);
        assert_eq!(laid.work_to(paint, Some(&cover), 0), 0);
        let fresh = Laid::of(paint, Some(&cover)).unwrap();
        assert!(laid.image() == fresh.image(), "round {round}");
        let changed = (0..64)
            .filter(|i| !Arc::ptr_eq(before.tile(*i).unwrap(), laid.image().tile(*i).unwrap()))
            .count();
        assert!(round % 10 == 9 || changed <= 9, "{changed} tiles laid");
    }
}

#[test]
fn unpainted_tiles_are_shared_and_show_the_material() {
    let image = Image::new(1024).unwrap();
    let laid = Laid::of(Paint::Colour(&image, &Base::of([1.0, 0.0, 0.5])), None).unwrap();
    assert_eq!(laid.image().pixel(700, 3), [255, 0, 128, 255]);
    assert_eq!(laid.memory_size(), 0, "one tile for all");
    // Another base colour: every tile again.
    let mut laid = laid;
    let base = Base::of([0.0; 3]);
    let paint = Paint::Colour(&image, &base);
    assert_eq!(laid.work_to(paint, None, 0), 256);
    laid.update_while(paint, None, &|| true);
    assert_eq!(laid.image().pixel(700, 3), [0, 0, 0, 255]);
}

#[test]
fn a_tile_painted_all_over_is_the_mixs_own() {
    // Nothing to work out and nothing more to keep: a filled texture is
    // laid for free.
    let mut image = Image::new(256).unwrap();
    for index in 0..image.tile_count() {
        image.set_tile(index, Some(Arc::new([9, 80, 200, 255].repeat(64 * 64))));
    }
    image.set_pixel(0, 0, [9, 80, 200, 254]);
    let base = Base::of([0.7, 0.7, 0.7]);
    let laid = Laid::of(Paint::Colour(&image, &base), None).unwrap();
    let shared = |i: usize| Arc::ptr_eq(laid.image().tile(i).unwrap(), image.tile(i).unwrap());
    assert!((1..image.tile_count()).all(shared));
    assert!(!shared(0), "a hair see-through");
    assert_eq!(laid.memory_size(), crate::image::TILE_BYTES);
    assert_eq!(laid.image().pixel(0, 0)[3], 255);
}

#[test]
fn half_covered_paint_is_mixed_as_the_layers_mix() {
    // The painter's review (R2): 20 over 187 at a quarter, a half and
    // three quarters came out 165, 138 and 101 in the view.
    let base = Base::of([187.0 / 255.0; 3]);
    for (alpha, shown) in [(64, 145), (128, 103), (191, 62), (0, 187), (255, 20)] {
        assert_eq!(base.under([20, 20, 20, alpha]), [shown; 3]);
        // As a fill layer of the material's colour under it would look.
        let mut set = crate::TextureSet::new(64).unwrap();
        set.layers = vec![
            crate::Layer::fill("Under", [187, 187, 187, 255]),
            crate::Layer::fill("Paint", [20, 20, 20, alpha]),
        ];
        let mixed = crate::composite::pixel_at(&set, 1, 1);
        assert!(mixed[0].abs_diff(shown) <= 1, "{mixed:?} for {shown}");
    }
}

#[test]
fn the_sum_is_the_one_the_export_always_wrote() {
    // In decimals, as it was: never more than a hair's rounding apart.
    let mut apart = 0;
    for colour in [[0.735, 0.735, 0.74], [1.0, 0.0, 0.5], [0.123, 0.456, 0.789]] {
        let base = Base::of(colour);
        for a in 0..=255u8 {
            for p in 0..=255u8 {
                let shown = base.under([p, p, p, a]);
                for c in 0..3 {
                    let k = f32::from(a) / 255.0;
                    let was = (colour[c] * 255.0 * (1.0 - k) + f32::from(p) * k).round() as u8;
                    assert!(shown[c].abs_diff(was) <= 1);
                    apart += usize::from(shown[c] != was);
                }
            }
        }
    }
    assert!(apart < 200, "{apart} of 589,824 differ");
}

#[test]
fn textures_of_odd_sizes_are_laid_within_their_edges() {
    let mut rng = Rng(3);
    let image = noisy(&mut rng, 100);
    let mut cover = Coverage::new(100);
    cover.add([
        Vec2::new(0.1, 0.1),
        Vec2::new(0.9, 0.1),
        Vec2::new(0.9, 0.9),
    ]);
    let cover = Arc::new(cover);
    let base = Base::of([0.5; 3]);
    let paint = Paint::Colour(&image, &base);
    let laid = Laid::of(paint, Some(&cover)).unwrap();
    assert!(laid.image().to_rgba() == by_hand(paint, &cover));
    // Nothing is written past the texture's edge.
    let last = laid.image().tile(3).unwrap();
    assert_eq!(last[TILE_BYTES - 4..], [0; 4]);
}

/// How long laying takes: `cargo test -p paint --release laid_speed --
/// --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn laid_speed() {
    let mut rng = Rng(5);
    for size in [2048, 4096] {
        let mut image = noisy(&mut rng, size);
        let cover = pieces(&mut rng, size);
        let base = &Base::of([0.7; 3]);
        let time = |what: &str, work: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            work();
            println!(
                "{size}: {what} {:.2} ms",
                start.elapsed().as_secs_f64() * 1e3
            );
        };
        time("covering", &mut || drop(pieces(&mut Rng(5), size)));
        let mut laid = Laid::empty(size).unwrap();
        time("all", &mut || {
            laid.update_while(Paint::Colour(&image, base), Some(&cover), &|| true);
        });
        time("one tile's colours, 1000 times", &mut || {
            let (base, mut out) = (Base::of([0.7; 3]), vec![0; TILE_BYTES]);
            for _ in 0..1000 {
                Paint::Colour(&image, &base).fill(std::hint::black_box(0), &mut out);
            }
        });
        time("one tile laid, 1000 times", &mut || {
            let base = Base::of([0.7; 3]);
            for _ in 0..1000 {
                std::hint::black_box(lay_tile(Paint::Colour(&image, &base), None, 0));
            }
        });
        time("one tile laid by an edge, 1000 times", &mut || {
            let base = Base::of([0.7; 3]);
            let index = (0..cover.size() as usize)
                .find(|i| (0..64).any(|y| ![0, u64::MAX].contains(&cover.row(*i, y))))
                .unwrap();
            for _ in 0..1000 {
                let paint = Paint::Colour(&image, &base);
                std::hint::black_box(lay_tile(paint, Some(&cover), index));
            }
        });
        for y in 0..200 {
            for x in 0..200 {
                image.set_pixel(500 + x, 500 + y, [9; 4]);
            }
        }
        time("a dab 200 texels wide", &mut || {
            laid.update_while(Paint::Colour(&image, base), Some(&cover), &|| true);
        });
    }
}
