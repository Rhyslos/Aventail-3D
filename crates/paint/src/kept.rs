//! A texture set put away, as Unwrap History keeps the painting with each
//! version of the unwrap ([decision 0346](../../../docs/decisions/0346-unwrap-history.md)).
//!
//! Keeping one costs nothing at first: the set is shared, as the undo
//! history shares it. [`KeptPaint::pack`], on a thread of its own, then
//! packs its tiles one by one (as a project file holds them, so saving
//! only copies them) and lets the set go. Looking at it or going back to
//! it unpacks it again, texel for texel as it was.
//!
//! Its strokes and settings stay as they are: they are small, and shared
//! with the layers they were painted on.

use crate::composite::Composite;
use crate::follow::{images, images_mut, lay_touches};
use crate::image::{Image, TILE_BYTES};
use crate::set::TextureSet;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How hard zstd works on a tile: quick, as saving waits for it.
pub const PACK_LEVEL: i32 = 1;

/// One tile packed: its own bytes when they are as many as a tile's (it
/// wouldn't get smaller), else packed with zstd.
pub type PackedTile = Arc<Vec<u8>>;

/// Pixels across the small picture of a kept painting.
pub const SMALL: u32 = 128;

/// Packs tiles one after another.
pub struct Packer(Option<zstd::bulk::Compressor<'static>>);

impl Default for Packer {
    fn default() -> Self {
        Self(zstd::bulk::Compressor::new(PACK_LEVEL).ok())
    }
}

impl Packer {
    /// `tile` packed: its own bytes if that is no smaller, or if packing
    /// fails.
    pub fn pack(&mut self, tile: &[u8]) -> Vec<u8> {
        self.0
            .as_mut()
            .and_then(|p| p.compress(tile).ok())
            .filter(|p| p.len() < TILE_BYTES)
            .unwrap_or_else(|| tile.to_vec())
    }
}

/// Unpacks `bytes`, one tile's, into `pixels` (whatever was in it goes).
/// `None` when they aren't one whole tile's.
pub fn unpack(
    unpacker: &mut zstd::bulk::Decompressor<'_>,
    bytes: &[u8],
    pixels: &mut Vec<u8>,
) -> Option<()> {
    pixels.clear();
    pixels.reserve_exact(TILE_BYTES);
    if bytes.len() == TILE_BYTES {
        pixels.extend_from_slice(bytes);
        return Some(());
    }
    // Never more than the room there is: a tile that would unpack to more
    // is an error.
    let length = unpacker.decompress_to_buffer(bytes, pixels).ok()?;
    (length == TILE_BYTES && pixels.len() == TILE_BYTES).then_some(())
}

/// A texture set with its tiles packed.
#[derive(Debug, Clone, PartialEq)]
pub struct Packed {
    /// The set without its pixels: every image in it is empty.
    pub bare: TextureSet,
    /// The painted tiles of each of its images, by their place in it, in
    /// the order [`image_count`] counts them.
    pub images: Vec<Vec<(u32, PackedTile)>>,
    /// The set mixed, [`SMALL`] pixels across, to show in a list.
    pub small: Option<Image>,
}

/// How many images `set` holds: each layer's paint (or, for a group, its
/// layers'), then its mask (as made and as
/// touched up, if it was), then its channels.
pub fn image_count(set: &TextureSet) -> usize {
    images(&set.layers).len()
}

/// How many tiles go to a thread at least.
const PER_THREAD: usize = 32;

impl Packed {
    /// `set` packed, on every core.
    pub fn of(set: &TextureSet) -> Self {
        let whole = images(&set.layers);
        let tiles: Vec<(usize, u32, &[u8])> = whole
            .iter()
            .enumerate()
            .flat_map(|(i, image)| {
                let tiles = image.tiles().iter().enumerate();
                tiles
                    .filter_map(move |(at, tile)| Some((i, at as u32, tile.as_deref()?.as_slice())))
            })
            .collect();
        let parts = mesh::parallel::in_parallel_from(tiles.len(), PER_THREAD, |range| {
            let mut packer = Packer::default();
            tiles[range]
                .iter()
                .map(|(i, at, tile)| (*i, *at, Arc::new(packer.pack(tile))))
                .collect::<Vec<_>>()
        });
        let mut packed = vec![Vec::new(); whole.len()];
        for (i, at, tile) in parts.into_iter().flatten() {
            packed[i].push((at, tile));
        }
        Self {
            bare: bare(set),
            images: packed,
            small: small(set),
        }
    }

    /// Whether its tiles belong in the images they are given for: each in
    /// a place of its own, and no longer than a tile. (Whether they unpack
    /// is found out when they are, [`Self::whole`].)
    pub fn is_valid(&self) -> bool {
        let empty = images(&self.bare.layers);
        self.bare.is_valid()
            && self.small.as_ref().is_none_or(|i| i.size() == SMALL)
            && empty.len() == self.images.len()
            && empty.iter().zip(&self.images).all(|(image, tiles)| {
                let mut seen = vec![false; image.tile_count()];
                image.is_empty()
                    && tiles.iter().all(|(at, tile)| {
                        let new = seen
                            .get_mut(*at as usize)
                            .is_some_and(|s| !std::mem::replace(s, true));
                        new && !tile.is_empty() && tile.len() <= TILE_BYTES
                    })
            })
    }

    /// The set as it was, on every core; `None` when a tile is damaged.
    pub fn whole(&self) -> Option<TextureSet> {
        // A tile in several places is unpacked once, and shared.
        let mut numbers: HashMap<*const Vec<u8>, usize> = HashMap::new();
        let mut tiles: Vec<&PackedTile> = Vec::new();
        for (_, tile) in self.images.iter().flatten() {
            numbers.entry(Arc::as_ptr(tile)).or_insert_with(|| {
                tiles.push(tile);
                tiles.len() - 1
            });
        }
        let parts = mesh::parallel::in_parallel_from(tiles.len(), PER_THREAD, |range| {
            let mut unpacker = zstd::bulk::Decompressor::new().ok()?;
            tiles[range]
                .iter()
                .map(|tile| {
                    let mut pixels = Vec::new();
                    unpack(&mut unpacker, tile, &mut pixels)?;
                    Some(Arc::new(pixels))
                })
                .collect::<Option<Vec<_>>>()
        });
        let mut whole = Vec::with_capacity(tiles.len());
        for part in parts {
            whole.extend(part?);
        }
        let mut set = self.bare.clone();
        for (image, tiles) in images_mut(&mut set.layers).into_iter().zip(&self.images) {
            for (at, tile) in tiles {
                let number = numbers.get(&Arc::as_ptr(tile))?;
                image.set_tile(*at as usize, Some(Arc::clone(&whole[*number])));
            }
        }
        lay_touches(&mut set.layers);
        Some(set)
    }

    /// Every packed tile.
    pub fn tiles(&self) -> impl Iterator<Item = &PackedTile> {
        self.images.iter().flatten().map(|(_, tile)| tile)
    }

    /// Shares the tiles that are just like one of `others`'.
    fn share(&mut self, others: &[Arc<Packed>]) {
        let key = |tile: &[u8]| {
            let mut hash = DefaultHasher::new();
            tile.hash(&mut hash);
            hash.finish()
        };
        let mut known: HashMap<u64, PackedTile> = HashMap::new();
        for tile in others.iter().flat_map(|o| o.tiles()) {
            known.entry(key(tile)).or_insert_with(|| Arc::clone(tile));
        }
        for (_, tile) in self.images.iter_mut().flatten() {
            let same = known.entry(key(tile)).or_insert_with(|| Arc::clone(tile));
            if **same == **tile {
                *tile = Arc::clone(same);
            }
        }
    }
}

/// `set` without its pixels.
fn bare(set: &TextureSet) -> TextureSet {
    let mut out = set.clone();
    for image in images_mut(&mut out.layers) {
        if let Some(empty) = Image::new(image.size()) {
            *image = empty;
        }
    }
    lay_touches(&mut out.layers);
    out
}

/// `set` mixed, [`SMALL`] pixels across, to show in a list: each of its images looked at in a
/// few places for each pixel, then mixed.
pub fn small(set: &TextureSet) -> Option<Image> {
    let mut out = set.clone();
    out.size = SMALL;
    for image in images_mut(&mut out.layers) {
        if let Some(less) = looked_at(image) {
            *image = less;
        }
    }
    lay_touches(&mut out.layers);
    Composite::of(&out).map(|mix| mix.image().clone())
}

/// `image` at [`SMALL`] pixels across: each the average of up to 3 by 3
/// texels spread over those it stands for.
fn looked_at(image: &Image) -> Option<Image> {
    let mut out = Image::new(SMALL)?;
    let step = f64::from(image.size()) / f64::from(SMALL);
    let across = step.ceil().clamp(1.0, 3.0) as u32;
    let place = |v: u32, k: u32| {
        let at = (f64::from(v) + (f64::from(k) + 0.5) / f64::from(across)) * step;
        (at as u32).min(image.size() - 1)
    };
    for y in 0..SMALL {
        for x in 0..SMALL {
            let mut sum = [0u32; 4];
            for ky in 0..across {
                for kx in 0..across {
                    let p = image.pixel(place(x, kx), place(y, ky)).map(u32::from);
                    for c in 0..3 {
                        sum[c] += p[c] * p[3];
                    }
                    sum[3] += p[3];
                }
            }
            if sum[3] > 0 {
                let c = |c: usize| ((sum[c] + sum[3] / 2) / sum[3]) as u8;
                let a = sum[3] / (across * across);
                out.set_pixel(x, y, [c(0), c(1), c(2), a as u8]);
            }
        }
    }
    Some(out)
}

/// A texture set put away.
pub struct KeptPaint {
    /// How big its textures are.
    size: u32,
    state: Mutex<State>,
}

#[derive(Clone)]
enum State {
    /// The set itself, until it is packed.
    Whole(Arc<TextureSet>),
    Packed(Arc<Packed>),
}

impl std::fmt::Debug for KeptPaint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptPaint")
            .field("size", &self.size)
            .field("packed", &self.if_packed().is_some())
            .finish_non_exhaustive()
    }
}

impl PartialEq for KeptPaint {
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        if self.size != other.size {
            return false;
        }
        match (self.now(), other.now()) {
            (State::Whole(a), State::Whole(b)) => Arc::ptr_eq(&a, &b) || a == b,
            (State::Packed(a), State::Packed(b)) => Arc::ptr_eq(&a, &b) || a == b,
            (State::Whole(a), State::Packed(b)) | (State::Packed(b), State::Whole(a)) => {
                b.whole().is_some_and(|b| *a == b)
            }
        }
    }
}

impl KeptPaint {
    /// `set` kept as it is: nothing is copied.
    pub fn of(set: Arc<TextureSet>) -> Self {
        Self {
            size: set.size,
            state: Mutex::new(State::Whole(set)),
        }
    }

    /// One read from a file, packed; `None` when it isn't sound
    /// ([`Packed::is_valid`]).
    pub fn from_packed(packed: Packed) -> Option<Self> {
        packed.is_valid().then(|| Self {
            size: packed.bare.size,
            state: Mutex::new(State::Packed(Arc::new(packed))),
        })
    }

    /// Pixels across its textures.
    pub fn size(&self) -> u32 {
        self.size
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> State {
        self.state().clone()
    }

    /// It packed, if it has been.
    pub fn if_packed(&self) -> Option<Arc<Packed>> {
        match self.now() {
            State::Packed(packed) => Some(packed),
            State::Whole(_) => None,
        }
    }

    /// Packs it, if it hasn't been, and lets the whole set go. Tiles just
    /// like those of `others` are shared with them. For a thread of its
    /// own: a big painting takes a while.
    pub fn pack(&self, others: &[Arc<Packed>]) -> Arc<Packed> {
        // (Not while holding on to it: the window may ask meanwhile.)
        let set = match self.now() {
            State::Packed(packed) => return packed,
            State::Whole(set) => set,
        };
        let mut packed = Packed::of(&set);
        packed.share(others);
        let packed = Arc::new(packed);
        *self.state() = State::Packed(Arc::clone(&packed));
        packed
    }

    /// Its small picture, [`SMALL`] pixels across.
    pub fn small(&self) -> Option<Image> {
        match self.now() {
            State::Packed(packed) => packed.small.clone(),
            State::Whole(set) => small(&set),
        }
    }

    /// The set as it was; `None` when its tiles are damaged.
    pub fn whole(&self) -> Option<Arc<TextureSet>> {
        match self.now() {
            State::Whole(set) => Some(set),
            State::Packed(packed) => packed.whole().map(Arc::new),
        }
    }

    /// Roughly how many bytes it holds that nothing else does: its packed
    /// tiles, or, until it is packed, a guess at them.
    pub fn memory_size(&self) -> usize {
        match self.now() {
            State::Packed(packed) => packed.tiles().map(|t| t.len()).sum(),
            State::Whole(set) => {
                let tiles: usize = images(&set.layers).iter().map(|i| i.painted_tiles()).sum();
                tiles * (TILE_BYTES / 8)
            }
        }
    }
}

#[cfg(test)]
mod tests;
