//! Version 115 of the project file ([decision 0319](../../../../docs/decisions/0319-painted-tiles-packed-one-by-one.md)):
//! version 114's, with the painted tiles in a part of their own after the
//! scene, each packed on its own. A layer in the scene names its tiles by
//! their number there (`v64::TilePixels::Stored`).
//!
//! Before, the tiles lay unpacked in the scene, which may unpack to
//! 512 MB at most ([`crate::limits::MAX_UNPACKED`], against files made to
//! cause trouble): eight layers 4096 pixels across reached it, and the
//! project then couldn't be saved. Now that limit is the scene's alone,
//! and how much paint a file may unpack to grows with the file
//! ([`paint_allowed`]), so a small file still can't claim gigabytes.
//!
//! After the scene's last byte, when anything is painted:
//!
//! | Bytes | What |
//! |---|---|
//! | 4 | How many tiles there are (little-endian, as every number here) |
//! | each tile: 2 | How many bytes it takes: a whole tile's when it isn't packed (it wouldn't get smaller), [`SAME`] for one just like an earlier one |
//! | then | Its bytes (packed with zstd), or the earlier tile's number (4 bytes) |
//! | the rest | Zeros, only when the paint packs so well that the file would be too small for what it unpacks to |
//!
//! Tiles are packed and unpacked on several cores, and nothing holds the
//! paint twice: saving packs the document's own tiles, and checking the
//! saved copy unpacks one tile at a time to compare it with the one it was
//! made from.
//!
//! From version 120 the tiles of Unwrap History's paintings come after the
//! others in the same part. They are packed already, in the same way, and
//! stay packed when the project opens (`v120`).

use super::v1::Problem;
use super::v64::{LayerV64, PaintV64, TilePixels, TileV64};
use crate::limits::{Bounded, MAX_UNPACKED};
use paint::TILE_BYTES;
use paint::kept::{PackedTile, Packer};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use words::tr;

/// The first format version with the tiles apart.
pub(super) const FIRST: u32 = 115;
/// A tile's pixels, shared with the document's images.
pub(super) type Tile = Arc<Vec<u8>>;

/// In place of a tile's length: the tile is just like an earlier one.
const SAME: u16 = u16::MAX;
/// How many times larger than its packed tiles a file's paint may be,
/// past the first [`MAX_UNPACKED`]. Paint packs to between a half and a
/// fiftieth.
const GROWTH: u64 = 128;
/// Tiles packed at a time (64 MB of them): what is held twice while
/// saving.
const BATCH: usize = 4096;

/// How much paint a file whose tiles part is `packed` bytes long may
/// unpack to: `free` and more with every byte.
fn paint_allowed(packed: usize, free: u64) -> u64 {
    free.saturating_add((packed as u64).saturating_mul(GROWTH))
}

/// How much paint `count` different tiles are.
fn paint_in(count: usize) -> u64 {
    count as u64 * TILE_BYTES as u64
}

fn damaged() -> Problem {
    tr("its painted textures are damaged").into()
}

// ------------------------------------------------------------ the scene ---

/// Calls `visit` with every list of tiles in `paint`, in a set order.
fn each_list(paint: &mut PaintV64, visit: &mut Visit<'_>) -> Result<(), Problem> {
    for set in paint.sets.iter_mut() {
        for layer in set.layers.iter_mut() {
            each_list_of(layer, visit)?;
        }
    }
    Ok(())
}

/// What is done with each list of tiles.
type Visit<'a> = dyn FnMut(&mut Bounded<TileV64>) -> Result<(), Problem> + 'a;

/// [`each_list`], for one layer and those in it.
fn each_list_of(layer: &mut LayerV64, visit: &mut Visit<'_>) -> Result<(), Problem> {
    visit(&mut layer.tiles)?;
    if let Some(mask) = &mut layer.mask {
        visit(&mut mask.tiles)?;
    }
    if let Some(c) = &mut layer.channels {
        let parts = [&mut c.roughness, &mut c.metal, &mut c.glow, &mut c.height];
        for part in parts.into_iter().flatten() {
            visit(&mut part.tiles)?;
        }
    }
    for child in layer.children.iter_mut().flat_map(|c| c.iter_mut()) {
        each_list_of(child, visit)?;
    }
    Ok(())
}

/// Takes the pixels out of `paint`, leaving each tile's number, and
/// returns them in order. A tile shared by several layers is taken once.
pub(super) fn take_tiles(paint: &mut PaintV64) -> Vec<Tile> {
    let mut tiles: Vec<Tile> = Vec::new();
    let mut numbers: HashMap<*const Vec<u8>, u32> = HashMap::new();
    let taken = each_list(paint, &mut |list| {
        for tile in list.iter_mut() {
            if let TilePixels::Held(pixels) = &tile.pixels {
                let number = *numbers.entry(Arc::as_ptr(pixels)).or_insert_with(|| {
                    tiles.push(Arc::clone(pixels));
                    (tiles.len() - 1) as u32
                });
                tile.pixels = TilePixels::Stored(number);
            }
        }
        Ok(())
    });
    debug_assert!(taken.is_ok(), "taking never fails");
    tiles
}

/// Puts the pixels `tiles` back in the place of their numbers in `paint`.
pub(super) fn put_back(paint: &mut PaintV64, tiles: &[Tile]) -> Result<(), Problem> {
    each_list(paint, &mut |list| {
        for tile in list.iter_mut() {
            if let TilePixels::Stored(number) = tile.pixels {
                let pixels = tiles.get(number as usize).ok_or_else(damaged)?;
                tile.pixels = TilePixels::Held(Arc::clone(pixels));
            }
        }
        Ok(())
    })
}

// ------------------------------------------------------------ the tiles ---

/// `work` done on `items` in as many runs as there are cores but one (the
/// window keeps drawing meanwhile), each on a thread of its own; `work`
/// gets where its run starts. The answers come in order.
fn side_by_side<T: Sync, R: Send>(items: &[T], work: impl Fn(usize, &[T]) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let each = items.len().div_ceil((cores - 1).max(1)).max(1);
    let work = &work;
    std::thread::scope(|scope| {
        let threads: Vec<_> = items
            .chunks(each)
            .enumerate()
            .map(|(i, run)| scope.spawn(move || work(i * each, run)))
            .collect();
        threads
            .into_iter()
            .map(|t| {
                t.join()
                    .unwrap_or_else(|why| std::panic::resume_unwind(why))
            })
            .collect()
    })
}

/// The tiles of a file: those of its paint, and those kept packed after
/// them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Tiles {
    /// The paint's.
    pub(super) own: Vec<Tile>,
    /// Unwrap History's (version 120).
    pub(super) kept: Vec<PackedTile>,
}

/// Adds the part of the file holding `tiles` to `out`: nothing at all
/// when there are none.
pub(super) fn write_tiles(tiles: &Tiles, out: &mut Vec<u8>) {
    write_within(tiles, out, MAX_UNPACKED);
}

/// The records written so far, to find one just like another.
#[derive(Default)]
struct Written {
    /// Where each different tile's bytes are, by what they come to: its
    /// number and place in the file.
    seen: HashMap<u64, (u32, std::ops::Range<usize>)>,
    count: u32,
    different: usize,
}

impl Written {
    /// Adds a tile's packed `bytes`, or the number of one just like it.
    fn add(&mut self, bytes: &[u8], out: &mut Vec<u8>) {
        let mut hash = DefaultHasher::new();
        bytes.hash(&mut hash);
        let hash = hash.finish();
        let number = self.count;
        self.count += 1;
        // (Tiles alike pack to the same bytes, and only they do.)
        if let Some((first, place)) = self.seen.get(&hash)
            && out[place.clone()] == *bytes
        {
            out.extend_from_slice(&SAME.to_le_bytes());
            out.extend_from_slice(&first.to_le_bytes());
            return;
        }
        self.different += 1;
        out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        let start = out.len();
        out.extend_from_slice(bytes);
        self.seen.entry(hash).or_insert((number, start..out.len()));
    }
}

/// [`write_tiles`], for a reader that allows `free` bytes of paint in any
/// file (as tests do, with less).
pub(super) fn write_within(tiles: &Tiles, out: &mut Vec<u8>, free: u64) {
    let Tiles { own, kept } = tiles;
    if own.is_empty() && kept.is_empty() {
        return;
    }
    let start = out.len();
    out.extend_from_slice(&((own.len() + kept.len()) as u32).to_le_bytes());
    let mut written = Written::default();
    for run in own.chunks(BATCH) {
        let done = side_by_side(run, |_, run| {
            let mut packer = Packer::default();
            run.iter()
                .map(|tile| packer.pack(tile))
                .collect::<Vec<_>>()
        });
        for bytes in done.into_iter().flatten() {
            written.add(&bytes, out);
        }
    }
    for tile in kept {
        written.add(tile, out);
    }
    // Paint that packs better than a file may unpack is given room, so
    // whatever can be painted can be saved.
    let allowed = paint_allowed(out.len() - start, free);
    let short = paint_in(written.different).saturating_sub(allowed);
    out.resize(out.len() + short.div_ceil(GROWTH) as usize, 0);
}

/// One tile as it lies in the file.
#[derive(Debug, Clone, Copy)]
pub(super) enum Record<'a> {
    /// Its bytes, packed or whole.
    Bytes(&'a [u8]),
    /// Just like an earlier one, which has bytes of its own.
    Same(u32),
}

/// The tiles in `part`, still packed: checked to be all there, and to
/// unpack to no more than a file that size may, `free` bytes of paint
/// being allowed in any.
pub(super) fn records(part: &[u8], free: u64) -> Result<Vec<Record<'_>>, Problem> {
    let mut rest = part;
    let mut take = |n: usize| -> Result<&[u8], Problem> {
        let (now, later) = rest.split_at_checked(n).ok_or_else(damaged)?;
        rest = later;
        Ok(now)
    };
    let number = |b: &[u8]| b.iter().rev().fold(0u32, |n, b| n << 8 | u32::from(*b));
    let count = number(take(4)?) as usize;
    // Room only for as many as could be there.
    let mut out = Vec::with_capacity(count.min(part.len() / 2));
    let mut different = 0;
    for _ in 0..count {
        let length = number(take(2)?);
        if length == u32::from(SAME) {
            let earlier = number(take(4)?);
            if !matches!(out.get(earlier as usize), Some(Record::Bytes(_))) {
                return Err(damaged());
            }
            out.push(Record::Same(earlier));
            continue;
        }
        if length as usize > TILE_BYTES {
            return Err(damaged());
        }
        different += 1;
        if paint_in(different) > paint_allowed(part.len(), free) {
            return Err(tr(crate::limits::TOO_MUCH).into());
        }
        out.push(Record::Bytes(take(length as usize)?));
    }
    if count == 0 || rest.iter().any(|b| *b != 0) {
        return Err(damaged());
    }
    Ok(out)
}

/// Unpacks `bytes`, one tile's, into `pixels` (whatever was in it goes).
fn unpack(
    unpacker: &mut zstd::bulk::Decompressor<'_>,
    bytes: &[u8],
    pixels: &mut Vec<u8>,
) -> Result<(), Problem> {
    paint::kept::unpack(unpacker, bytes, pixels).ok_or_else(damaged)
}

/// The tiles in `part`, the part of a file after its scene. Those from
/// number `kept_from` on stay packed.
///
/// With `made_from` (the tiles the part was just made from, when checking
/// a save), each is only compared with the one it was made from, and that
/// one is given back.
pub(super) fn read_tiles(
    part: &[u8],
    kept_from: usize,
    made_from: Option<&Tiles>,
) -> Result<Tiles, Problem> {
    if part.is_empty() {
        return Ok(Tiles::default());
    }
    let records = records(part, MAX_UNPACKED)?;
    let (own, kept) = records.split_at(kept_from.min(records.len()));
    if made_from.is_some_and(|t| t.own.len() != own.len() || t.kept.len() != kept.len()) {
        return Err(damaged());
    }
    Ok(Tiles {
        own: read_own(own, made_from.map(|t| t.own.as_slice()))?,
        kept: read_kept(&records, own.len(), made_from.map(|t| t.kept.as_slice()))?,
    })
}

/// The tiles from number `from` on, packed as they are; one like another
/// shares it.
fn read_kept(
    records: &[Record<'_>],
    from: usize,
    made_from: Option<&[PackedTile]>,
) -> Result<Vec<PackedTile>, Problem> {
    let mut shared: HashMap<usize, PackedTile> = HashMap::new();
    let mut out = Vec::with_capacity(records.len() - from);
    for (i, record) in records.iter().enumerate().skip(from) {
        let (number, bytes) = match record {
            Record::Bytes(bytes) => (i, *bytes),
            Record::Same(first) => match records.get(*first as usize) {
                Some(Record::Bytes(bytes)) => (*first as usize, *bytes),
                _ => return Err(damaged()),
            },
        };
        if let Some(known) = made_from.and_then(|t| t.get(i - from)) {
            if known.as_slice() != bytes {
                return Err(damaged());
            }
            out.push(Arc::clone(known));
            continue;
        }
        let tile = shared
            .entry(number)
            .or_insert_with(|| Arc::new(bytes.to_vec()));
        out.push(Arc::clone(tile));
    }
    Ok(out)
}

/// The tiles `records` hold, unpacked.
fn read_own(records: &[Record<'_>], made_from: Option<&[Tile]>) -> Result<Vec<Tile>, Problem> {
    let runs = side_by_side(records, |start, run| {
        let mut unpacker = zstd::bulk::Decompressor::new().map_err(|_| damaged())?;
        let mut scratch = Vec::new();
        run.iter()
            .enumerate()
            .map(|(i, record)| {
                let known = made_from.map(|tiles| &tiles[start + i]);
                match (record, known) {
                    (Record::Same(first), Some(known)) => {
                        let same = made_from.is_some_and(|t| t[*first as usize] == *known);
                        same.then(|| Some(Arc::clone(known))).ok_or_else(damaged)
                    }
                    (Record::Same(_), None) => Ok(None),
                    (Record::Bytes(bytes), Some(known)) => {
                        unpack(&mut unpacker, bytes, &mut scratch)?;
                        let same = scratch == **known;
                        same.then(|| Some(Arc::clone(known))).ok_or_else(damaged)
                    }
                    (Record::Bytes(bytes), None) => {
                        let mut pixels = Vec::new();
                        unpack(&mut unpacker, bytes, &mut pixels)?;
                        Ok(Some(Arc::new(pixels)))
                    }
                }
            })
            .collect::<Result<Vec<Option<Tile>>, Problem>>()
    });
    let mut own: Vec<Option<Tile>> = Vec::with_capacity(records.len());
    for run in runs {
        own.extend(run?);
    }
    // Those just like an earlier one share it.
    records
        .iter()
        .zip(&own)
        .map(|(record, tile)| match (record, tile) {
            (_, Some(tile)) => Ok(Arc::clone(tile)),
            (Record::Same(first), None) => own
                .get(*first as usize)
                .cloned()
                .flatten()
                .ok_or_else(damaged),
            (Record::Bytes(_), None) => Err(damaged()),
        })
        .collect()
}
