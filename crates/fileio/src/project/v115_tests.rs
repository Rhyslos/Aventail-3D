//! Tests for version 115: painted tiles packed one by one in a part of
//! their own (decision 0319), so any amount of paint can be saved, and a
//! small hostile file still can't claim gigabytes.

use super::tests::{assert_same, header, refused};
use super::v114_tests::rich_document_v114;
use super::*;
use paint::{ChannelPart, Channels, Image, Layer, TILE_BYTES, TextureSet};
use scene::Command;
use std::sync::Arc;

/// A cheap number that looks random, from two.
fn mixed(a: u32, b: u32) -> u32 {
    let mut n = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2c1b_3c6d);
    n ^ (n >> 12)
}

/// How a full layer is painted, from the easiest to pack to the hardest.
#[derive(Debug, Clone, Copy)]
enum Look {
    /// One colour everywhere.
    Flat,
    /// Soft changes of colour with a little grain, as painted.
    Painted,
    /// Every pixel for itself.
    Noise,
}

/// An image `size` pixels across, painted everywhere, unlike any with
/// another `seed`.
fn full(size: u32, look: Look, seed: u32) -> Image {
    let mut image = Image::new(size).unwrap();
    let across = image.tiles_across();
    for index in 0..image.tile_count() as u32 {
        let (tx, ty) = (index % across, index / across);
        let mut tile = vec![255u8; TILE_BYTES];
        for (i, pixel) in tile.chunks_exact_mut(4).enumerate() {
            let (x, y) = (tx * 64 + i as u32 % 64, ty * 64 + i as u32 / 64);
            let colour = match look {
                Look::Flat => [seed as u8, 90, 200],
                Look::Painted => {
                    let grain = mixed(x + seed, y) % 5;
                    let wave = (((x + seed * 40) as f32 * 0.01).sin() * 60.0) as i32 + 120;
                    let c = wave as u32 + grain;
                    [c as u8, (y / 24) as u8, (c / 2) as u8]
                }
                Look::Noise => {
                    let n = mixed(x + size * y, seed);
                    [n as u8, (n >> 8) as u8, (n >> 16) as u8]
                }
            };
            pixel[..3].copy_from_slice(&colour);
        }
        image.set_tile(index as usize, Some(Arc::new(tile)));
    }
    image
}

/// A document whose material "Default" has `layers`.
fn painted(size: u32, layers: Vec<Layer>) -> Document {
    let mut set = TextureSet::new(size).unwrap();
    set.realism = true;
    set.layers = layers;
    let mut doc = Document::new();
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

/// Everything version 114 stores, painted in every place tiles can be: a
/// layer, its channels and mask, a layer in a group, and tiles shared by
/// two layers. The version 115 sample holds exactly this.
pub(crate) fn rich_document_v115() -> Document {
    let mut doc = rich_document_v114();
    let spot = |x: u32, shade: u8| {
        let mut image = Image::new(128).unwrap();
        for i in 0..40 {
            image.set_pixel(x + i % 8, 60 + i / 8, [shade, 90, 40, 255]);
        }
        image
    };
    let mut base = Layer::paint("Base", spot(3, 200));
    let mut mask = paint::Mask::new(128, true).unwrap();
    mask.image = spot(70, 0);
    base.mask = Some(mask);
    base.channels = Channels {
        roughness: Some(ChannelPart::Paint(spot(20, 120))),
        metal: Some(ChannelPart::Paint(spot(40, 10))),
        glow: Some(ChannelPart::Paint(spot(60, 90))),
        height: Some(ChannelPart::Paint(spot(80, 30))),
    };
    let twin = Layer::paint("Twin", base.image().unwrap().clone());
    let group = Layer::group("Group", vec![Layer::paint("Inside", spot(100, 7)), twin]);
    let mut set = TextureSet::new(128).unwrap();
    set.realism = true;
    set.layers = vec![base, group];
    doc.execute(Command::SetTextureSet {
        material: "Version 115".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

/// Where the part of `bytes` with the tiles starts.
fn tiles_at(bytes: &[u8]) -> usize {
    20 + u64::from_le_bytes(bytes[12..20].try_into().unwrap()) as usize
}

fn sets_of(doc: &Document) -> Vec<Arc<TextureSet>> {
    let sets = doc.scene().paint().sets();
    sets.map(|(_, s)| Arc::clone(s)).collect()
}

#[test]
fn paint_survives_a_round_trip_wherever_it_is() {
    let doc = rich_document_v115();
    let bytes = to_bytes(&doc).unwrap();
    assert_eq!(bytes[4..8], FORMAT_VERSION.to_le_bytes());
    let back = from_bytes(&bytes).unwrap();
    assert_same(&doc, &back);
    assert_eq!(sets_of(&doc), sets_of(&back));
    // Tiles two layers share are stored once, and shared again.
    let set = back.scene().paint().set("Version 115").unwrap();
    let twin = &set.layers[1].children().unwrap()[1];
    let tile = |l: &Layer| Arc::as_ptr(l.image().unwrap().tiles().iter().flatten().next().unwrap());
    assert_eq!(tile(&set.layers[0]), tile(twin));
}

#[test]
fn a_project_without_painting_has_no_part_for_tiles() {
    let bytes = to_bytes(&Document::new()).unwrap();
    assert_eq!(tiles_at(&bytes), bytes.len());
}

#[test]
fn paint_that_unpacks_to_more_than_the_scene_may_is_saved_and_opened() {
    // The December 2026 review: two layers with four maps each at 4096
    // pixels, 512 MB of tiles, couldn't be saved, backed up or kept in an
    // emergency copy. The tiles of each map are one shared tile here, as
    // the test needn't hold as much.
    let size = 4096;
    let flat = |shade: u8| {
        let mut image = Image::new(size).unwrap();
        let tile = Arc::new(vec![shade; TILE_BYTES]);
        for i in 0..image.tile_count() {
            image.set_tile(i, Some(Arc::clone(&tile)));
        }
        image
    };
    let layers = (0..3u8)
        .map(|n| {
            let mut layer = Layer::paint(format!("Material {n}"), flat(10 * n + 1));
            layer.channels = Channels {
                roughness: Some(ChannelPart::Paint(flat(10 * n + 2))),
                metal: Some(ChannelPart::Paint(flat(10 * n + 3))),
                height: Some(ChannelPart::Paint(flat(10 * n + 4))),
                glow: None,
            };
            layer
        })
        .collect();
    let doc = painted(size, layers);
    let paint: usize = 3 * 4 * 4096 * TILE_BYTES;
    assert!(paint as u64 > MAX_BODY);
    let bytes = to_bytes(&doc).unwrap();
    assert_eq!(sets_of(&from_bytes(&bytes).unwrap()), sets_of(&doc));
}

#[test]
fn tiles_just_alike_are_stored_once_and_shared_when_opened() {
    // 256 tiles of one colour, each its own copy.
    let doc = painted(1024, vec![Layer::paint("Flat", full(1024, Look::Flat, 9))]);
    let bytes = to_bytes(&doc).unwrap();
    let part = bytes.len() - tiles_at(&bytes);
    assert!(part < 256 * 6 + 200, "{part} bytes");
    let back = from_bytes(&bytes).unwrap();
    assert_eq!(sets_of(&back), sets_of(&doc));
    let set = &sets_of(&back)[0];
    let tiles = set.layers[0].image().unwrap().tiles();
    let first = tiles[0].as_ref().unwrap();
    assert!(tiles.iter().flatten().all(|t| Arc::ptr_eq(t, first)));
}

#[test]
fn paint_that_does_not_pack_is_stored_as_it_is() {
    let doc = painted(
        256,
        vec![Layer::paint("Noise", {
            let mut image = full(256, Look::Noise, 3);
            // The opacity too, so nothing repeats.
            for y in 0..256 {
                for x in 0..256 {
                    let mut p = image.pixel(x, y);
                    p[3] = mixed(x, y ^ 77) as u8 | 1;
                    image.set_pixel(x, y, p);
                }
            }
            image
        })],
    );
    let bytes = to_bytes(&doc).unwrap();
    assert_eq!(
        bytes.len() - tiles_at(&bytes),
        4 + 16 * (2 + TILE_BYTES),
        "every tile whole"
    );
    assert_eq!(sets_of(&from_bytes(&bytes).unwrap()), sets_of(&doc));
}

/// Tiles, each a colour of its own: they pack to almost nothing.
fn plain_tiles(count: u32) -> Vec<v115::Tile> {
    (0..count)
        .map(|n| Arc::new(n.to_le_bytes().repeat(TILE_BYTES / 4)))
        .collect()
}

/// `tiles` as a project's own paint.
fn own(tiles: &[v115::Tile]) -> v115::Tiles {
    v115::Tiles {
        own: tiles.to_vec(),
        kept: Vec::new(),
    }
}

/// The tiles of a part holding only a project's own paint.
fn read(part: &[u8], from: Option<&[v115::Tile]>) -> Result<Vec<v115::Tile>, v1::Problem> {
    let from = from.map(own);
    v115::read_tiles(part, usize::MAX, from.as_ref()).map(|t| t.own)
}

#[test]
fn a_small_file_cannot_claim_gigabytes() {
    // A megabyte of tiles, each saying it is unlike the others, that would
    // unpack to 730 MB: refused, before any of it is.
    let mut one = Vec::new();
    v115::write_tiles(&own(&plain_tiles(1)), &mut one);
    let mut bomb = 45_000u32.to_le_bytes().to_vec();
    bomb.extend(one[4..].repeat(45_000));
    assert!(bomb.len() < 1_500_000);
    let start = std::time::Instant::now();
    let why = read(&bomb, None).unwrap_err();
    assert!(why.contains("a limit was reached"), "{why}");
    assert!(start.elapsed().as_millis() < 500, "at once");
}

#[test]
fn paint_that_packs_to_almost_nothing_is_given_room() {
    // As if any file could hold only a megabyte of paint: 200 plain tiles
    // (3 MB) pack to a few kilobytes, too small a file for them. The file
    // is made larger, so it opens.
    let free = 1 << 20;
    let tiles = plain_tiles(200);
    let mut part = Vec::new();
    v115::write_within(&own(&tiles), &mut part, free);
    assert_eq!(v115::records(&part, free).unwrap().len(), 200);
    assert_eq!(read(&part, None).unwrap(), tiles);
    assert!(part.len() < 20_000, "{} bytes", part.len());
    // One byte less and it would be refused: no more room than needed.
    let why = v115::records(&part[..part.len() - 1], free).unwrap_err();
    assert!(why.contains("a limit was reached"), "{why}");
    // Paint that packs as paint does needs none.
    let mut plain = Vec::new();
    v115::write_tiles(&own(&tiles), &mut plain);
    assert!(plain.len() < part.len());
}

#[test]
fn damaged_tiles_are_refused() {
    let tiles = plain_tiles(3);
    let mut good = Vec::new();
    v115::write_tiles(&own(&tiles), &mut good);
    assert_eq!(read(&good, None).unwrap(), tiles);
    assert_eq!(read(&good, Some(&tiles)).unwrap(), tiles);
    // Checked against other tiles than it was made from.
    let mut other = tiles.clone();
    other[1] = Arc::new(vec![7; TILE_BYTES]);
    assert!(read(&good, Some(&other)).is_err());
    assert!(read(&good, Some(&tiles[..2])).is_err());
    let bad = |part: &[u8]| assert!(read(part, None).is_err(), "{part:?}");
    // Cut short anywhere, or with something after it.
    for cut in 1..good.len() {
        bad(&good[..cut]);
    }
    let mut longer = good.clone();
    longer.push(1);
    bad(&longer);
    // No tiles at all, far more than there are, one like a later one, and
    // one that unpacks to the wrong size.
    bad(&0u32.to_le_bytes());
    bad(&u32::MAX.to_le_bytes());
    bad(&[1, 0, 0, 0, 255, 255, 0, 0, 0, 0]);
    for size in [TILE_BYTES - 1, TILE_BYTES + 1, 10 * TILE_BYTES] {
        let packed = zstd::bulk::compress(&vec![5; size], 1).unwrap();
        let mut part = 1u32.to_le_bytes().to_vec();
        part.extend_from_slice(&(packed.len() as u16).to_le_bytes());
        part.extend_from_slice(&packed);
        bad(&part);
    }
}

#[test]
fn a_scene_naming_tiles_the_file_has_not_is_refused() {
    let full = to_bytes(&rich_document_v115()).unwrap();
    let without = &full[..tiles_at(&full)];
    assert!(matches!(refused(without), ProjectError::Damaged(_)));
    // An older file has no such part: neither the numbers nor the tiles
    // are taken from one.
    let mut older = full.clone();
    older[4..8].copy_from_slice(&114u32.to_le_bytes());
    assert!(matches!(refused(&older), ProjectError::Damaged(_)));
    let mut older = without.to_vec();
    older[4..8].copy_from_slice(&114u32.to_le_bytes());
    assert!(matches!(refused(&older), ProjectError::Damaged(_)));
}

#[test]
fn flipped_bytes_in_a_painted_file_never_crash_the_reader() {
    let full = to_bytes(&rich_document_v115()).unwrap();
    let tiles = tiles_at(&full);
    let mut state = 115u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state >> 20
    };
    for round in 0..600 {
        let mut bytes = full.clone();
        // Half of them among the tiles.
        let from = if round % 2 == 0 { tiles } else { 0 };
        for _ in 0..(next() % 3 + 1) {
            let at = from + (next() as usize) % (bytes.len() - from);
            bytes[at] ^= 1 << (next() % 8);
        }
        if let Ok(doc) = from_bytes(&bytes) {
            let _ = sets_of(&doc);
        }
    }
}

#[test]
fn a_file_that_is_not_a_project_is_refused_before_it_is_read() {
    let path = std::env::temp_dir().join(format!("v115-{}.avtl", std::process::id()));
    // A header for a body longer than any may be, or than the file is.
    for (length, large) in [(u64::MAX, true), (1_000, false)] {
        std::fs::write(&path, header(FORMAT_VERSION, 1, length)).unwrap();
        let why = open(&path).unwrap_err();
        assert_eq!(matches!(why, ProjectError::TooLarge), large, "{why}");
    }
    std::fs::write(&path, b"PK").unwrap();
    assert!(matches!(open(&path), Err(ProjectError::NotAProject)));
    // And a painted project saved twice, with the copy before kept.
    let doc = rich_document_v115();
    save(&path, &rich_document_v114()).unwrap();
    save(&path, &doc).unwrap();
    assert_eq!(sets_of(&open(&path).unwrap()), sets_of(&doc));
    let before = open(&backup_path(&path)).unwrap();
    assert_same(&rich_document_v114(), &before);
    let _ = std::fs::remove_file(backup_path(&path));
    let _ = std::fs::remove_file(&path);
}

const SAMPLE_V115: &[u8] = include_bytes!("../../tests/data/sample-v115.avtl");

#[test]
fn a_file_saved_by_format_version_115_opens_with_its_paint() {
    let doc = from_bytes(SAMPLE_V115).expect("the version 115 sample opens");
    assert_same(&rich_document_v115(), &doc);
    assert_eq!(sets_of(&doc), sets_of(&rich_document_v115()));
}

/// The most memory the program has held, in MB (Linux only).
fn most_memory() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|l| l.trim().trim_end_matches(" kB").parse::<u64>().ok())
        .map_or(0, |kb| kb / 1024)
}

/// Saving and opening layers painted full at 4096 pixels, timed. Run by
/// hand, in a release build, one line at a time for its memory:
/// `PAINT_LAYERS=8 cargo test --release -p fileio painted_layers_are_timed
/// -- --ignored --nocapture`.
#[test]
#[ignore = "heavy: up to gigabytes of paint; run by hand"]
fn painted_layers_are_timed() {
    use std::time::Instant;
    let count: u32 = std::env::var("PAINT_LAYERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let look = match std::env::var("PAINT_LOOK").as_deref() {
        Ok("noise") => Look::Noise,
        Ok("flat") => Look::Flat,
        _ => Look::Painted,
    };
    let layers = (0..count)
        .map(|n| Layer::paint(format!("Layer {n}"), full(4096, look, n + 1)))
        .collect();
    let doc = painted(4096, layers);
    let held = most_memory();
    let start = Instant::now();
    let bytes = to_bytes(&doc).unwrap();
    let saved = start.elapsed();
    let saving = most_memory() - held;
    let megabytes = bytes.len() / 1_000_000;
    let start = Instant::now();
    let back = from_bytes(&bytes).unwrap();
    let opened = start.elapsed();
    println!(
        "{count} {look:?} layers ({held} MB held): {megabytes} MB file, saved in {saved:.1?} \
         (+{saving} MB), opened in {opened:.1?} (+{} MB)",
        most_memory() - held - saving
    );
    drop(back);
}
