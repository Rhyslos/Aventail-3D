//! Paint as a surface shows it ([decision 0334](../../../docs/decisions/0334-paint-has-one-colour-everywhere.md)):
//! the mixed layers laid over the material's own colour, and the edges of
//! the UV pieces spread outwards, so nothing round a piece shows along its
//! seams. One sum, used by the views, the UV Editor, colour picking and
//! the export.
//!
//! [`Laid`] keeps such a picture up to date tile by tile. Its alpha says
//! which texels UV pieces cover (255) or not (0): a renderer weighs its
//! smaller copies with it, and nothing is see-through.

use crate::channel::{Channel, over_standard};
use crate::coverage::Coverage;
use crate::image::{Image, TILE, TILE_BYTES, Tile};
use std::collections::BTreeMap;
use std::sync::Arc;

/// How many rings of texels round each UV piece take its colours: enough
/// for a graphics card's smoothing, which looks at the next texel, and
/// the one after it where the surface turns away.
pub const RINGS: usize = 2;

/// A material's own colour, for paint to be laid over: the layers' own sum
/// (sRGB, straight alpha), so the colour looks under the paint as a fill
/// layer of it would. The parts that go by the paint's alpha are worked
/// out once, as whole numbers of 2⁻²³ of a level.
#[derive(Clone)]
pub struct Base {
    colour: [f32; 3],
    /// By alpha: what shows through of the colour, with a half to round
    /// by, and the paint's share.
    by_alpha: Vec<([u32; 3], u32)>,
}

impl Base {
    /// `colour`, sRGB from 0 to 1.
    pub fn of(colour: [f32; 3]) -> Self {
        let one = f64::from(1u32 << 23);
        let base = colour.map(|c| f64::from(c.clamp(0.0, 1.0)) * 255.0);
        let by_alpha = (0..=255u32)
            .map(|a| {
                let share = f64::from(a) / 255.0;
                // (A hair over a half, so that a half still rounds up.)
                let half = 0.5 + 256.0 / one;
                let under = base.map(|c| ((c * (1.0 - share) + half) * one) as u32);
                (under, (share * one).round() as u32)
            })
            .collect();
        Self { colour, by_alpha }
    }

    /// What `mixed` paint shows over it.
    #[inline]
    pub fn under(&self, mixed: [u8; 4]) -> [u8; 3] {
        let [r, g, b, a] = mixed;
        let Some((under, share)) = self.by_alpha.get(usize::from(a)) else {
            return [r, g, b];
        };
        let sum = |c: u8, under: u32| ((under + u32::from(c) * share) >> 23) as u8;
        [sum(r, under[0]), sum(g, under[1]), sum(b, under[2])]
    }
}

impl std::fmt::Debug for Base {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Base").field(&self.colour).finish()
    }
}

/// The light a mixed glow gives off: its colour by how much of it there is.
#[inline]
pub fn lit(mixed: [u8; 4]) -> [u8; 3] {
    let a = u32::from(mixed[3]);
    let k = |c: u8| ((u32::from(c) * a + 127) / 255) as u8;
    [k(mixed[0]), k(mixed[1]), k(mixed[2])]
}

/// What a [`Laid`] picture is made of.
#[derive(Debug, Clone, Copy)]
pub enum Paint<'a> {
    /// The mixed colour over the material's own.
    Colour(&'a Image, &'a Base),
    /// Roughness, metal and height, each over its standard value, in red,
    /// green and blue.
    Surface(&'a Image, &'a Image, &'a Image),
    /// The light given off.
    Glow(&'a Image),
}

impl<'a> Paint<'a> {
    fn images(self) -> [Option<&'a Image>; 3] {
        match self {
            Self::Colour(mix, _) | Self::Glow(mix) => [Some(mix), None, None],
            Self::Surface(a, b, c) => [Some(a), Some(b), Some(c)],
        }
    }

    fn size(self) -> u32 {
        self.images()[0].map_or(0, Image::size)
    }

    /// The kind of picture and its base colour: all of it is another when
    /// this is.
    fn made_as(self) -> (u8, [u32; 3]) {
        match self {
            Self::Colour(_, base) => (0, base.colour.map(f32::to_bits)),
            Self::Surface(..) => (1, [0; 3]),
            Self::Glow(_) => (2, [0; 3]),
        }
    }

    /// What a texel shows, given what its images hold there.
    fn shows(self, [a, b, c]: [[u8; 4]; 3]) -> [u8; 3] {
        match self {
            Self::Colour(_, base) => base.under(a),
            Self::Surface(..) => [
                over_standard(Channel::Roughness, a)[0],
                over_standard(Channel::Metal, b)[0],
                over_standard(Channel::Height, c)[0],
            ],
            Self::Glow(_) => lit(a),
        }
    }

    /// Texel (`x`, `y`), the texture going on past its edges.
    fn texel(self, x: i64, y: i64) -> [u8; 3] {
        let size = i64::from(self.size().max(1));
        let (x, y) = (x.rem_euclid(size) as u32, y.rem_euclid(size) as u32);
        self.shows(self.images().map(|i| i.map_or([0; 4], |i| i.pixel(x, y))))
    }

    /// Whether nothing is painted in tile `index`.
    fn is_bare(self, index: usize) -> bool {
        let images = self.images();
        images.iter().flatten().all(|i| i.tile(index).is_none())
    }

    /// All of tile `index`, opaque.
    fn fill(self, index: usize, out: &mut [u8]) {
        if self.is_bare(index) {
            let [r, g, b] = self.shows([[0; 4]; 3]);
            out.chunks_exact_mut(4)
                .for_each(|p| p.copy_from_slice(&[r, g, b, 255]));
            return;
        }
        if let Self::Colour(mix, base) = self
            && let Some(tile) = mix.tile(index)
        {
            for (out, p) in out.chunks_exact_mut(4).zip(tile.chunks_exact(4)) {
                let [r, g, b] = base.under([p[0], p[1], p[2], p[3]]);
                out.copy_from_slice(&[r, g, b, 255]);
            }
            return;
        }
        let tiles = self.images().map(|i| i.and_then(|i| i.tile(index)));
        for (i, out) in out.chunks_exact_mut(4).enumerate() {
            let at = tiles.map(|t| {
                t.map_or([0; 4], |t| {
                    [t[i * 4], t[i * 4 + 1], t[i * 4 + 2], t[i * 4 + 3]]
                })
            });
            let [r, g, b] = self.shows(at);
            out.copy_from_slice(&[r, g, b, 255]);
        }
    }
}

/// A picture of paint as a surface shows it, kept up to date.
#[derive(Clone)]
pub struct Laid {
    image: Image,
    /// What it was last made from.
    from: [Option<Image>; 3],
    made_as: Option<(u8, [u32; 3])>,
    cover: Option<Arc<Coverage>>,
    /// The tiles still to be laid, and whether their own paint changed (not
    /// only that beside them).
    behind: BTreeMap<usize, bool>,
    /// The tile with nothing painted in it, all covered and not covered
    /// at all: most of a new texture, so shared.
    bare: [Option<Tile>; 2],
}

impl std::fmt::Debug for Laid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Laid").field("image", &self.image).finish()
    }
}

impl Laid {
    /// Nothing laid yet, `size` texels across.
    pub fn empty(size: u32) -> Option<Self> {
        Some(Self {
            image: Image::new(size)?,
            from: [None, None, None],
            made_as: None,
            cover: None,
            behind: BTreeMap::new(),
            bare: [None, None],
        })
    }

    /// `paint` laid at once, over the texels `cover` says (all of them
    /// without).
    pub fn of(paint: Paint<'_>, cover: Option<&Arc<Coverage>>) -> Option<Self> {
        let mut laid = Self::empty(paint.size())?;
        laid.update_while(paint, cover, &|| true);
        Some(laid)
    }

    /// The picture: opaque colours, its alpha 255 where UV pieces cover
    /// the texture and 0 round them.
    pub fn image(&self) -> &Image {
        &self.image
    }

    /// About how many bytes it takes that nothing else holds.
    pub fn memory_size(&self) -> usize {
        let mixed = |index: usize| self.from[0].as_ref().and_then(|i| i.tile(index));
        let bare = |tile: &Tile| {
            let same = |b: &Option<Tile>| b.as_ref().is_some_and(|b| Arc::ptr_eq(b, tile));
            self.bare.iter().any(same)
        };
        let own = |(index, tile): &(usize, &Option<Tile>)| {
            tile.as_ref()
                .is_some_and(|t| !bare(t) && mixed(*index).is_none_or(|m| !Arc::ptr_eq(m, t)))
        };
        self.image.tiles().iter().enumerate().filter(own).count() * TILE_BYTES
    }

    /// About how many tiles there are to lay for `made` tiles mixed anew.
    pub fn work_to(&self, paint: Paint<'_>, cover: Option<&Arc<Coverage>>, made: usize) -> usize {
        if self.is_another(paint) {
            return self.image.tile_count();
        }
        let covered = match (&self.cover, cover) {
            (Some(a), Some(b)) if Arc::ptr_eq(a, b) => 0,
            (None, None) => 0,
            (Some(a), Some(b)) => (0..self.image.tile_count())
                .filter(|i| !a.same_tile(b, *i))
                .count(),
            _ => self.image.tile_count(),
        };
        self.behind.len() + made + covered
    }

    /// Whether `paint` is another kind of picture, size or base colour.
    fn is_another(&self, paint: Paint<'_>) -> bool {
        self.made_as != Some(paint.made_as()) || self.image.size() != paint.size()
    }

    /// Brought up to `paint` over the texels `cover` says (all of them
    /// without), as long as `go_on` says so: only the tiles that changed,
    /// and those whose edges take their colours.
    pub fn update_while(
        &mut self,
        paint: Paint<'_>,
        cover: Option<&Arc<Coverage>>,
        go_on: &dyn Fn() -> bool,
    ) {
        let cover = cover.filter(|c| c.size() == paint.size());
        self.find_behind(paint, cover);
        self.made_as = Some(paint.made_as());
        self.from = paint.images().map(|i| i.cloned());
        self.cover = cover.cloned();
        while !self.behind.is_empty() && go_on() {
            let part: Vec<usize> = self.behind.keys().copied().take(AT_A_TIME).collect();
            let tiles = lay_all(paint, self.cover.as_deref(), &part);
            for (index, tile) in part.into_iter().zip(tiles) {
                let changed = self.behind.remove(&index).unwrap_or_default();
                self.put(index, tile, changed, paint);
            }
        }
    }

    /// Puts a tile just laid in its place, the old one left when it is the
    /// same (so nothing is uploaded for it). One whose own paint `changed`
    /// isn't looked through for that: it hardly ever is.
    fn put(&mut self, index: usize, (tile, uniform): LaidTile, changed: bool, paint: Paint<'_>) {
        if !changed
            && let Some(old) = self.image.tile(index)
            && *old == tile
        {
            return;
        }
        let tile = match uniform.filter(|_| paint.is_bare(index)) {
            Some(covered) => {
                let kept = self.bare[usize::from(covered)].take();
                let bare = kept.filter(|b| *b == tile).unwrap_or(tile);
                self.bare[usize::from(covered)] = Some(Arc::clone(&bare));
                bare
            }
            None => tile,
        };
        self.image.set_tile(index, Some(tile));
    }

    /// Adds the tiles `paint` and `cover` change to those to be laid.
    fn find_behind(&mut self, paint: Paint<'_>, cover: Option<&Arc<Coverage>>) {
        if self.is_another(paint) {
            if self.image.size() != paint.size()
                && let Some(image) = Image::new(paint.size())
            {
                self.image = image;
            }
            self.behind = (0..self.image.tile_count()).map(|i| (i, false)).collect();
            return;
        }
        let same_cover = match (&self.cover, cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => {
                self.behind = (0..self.image.tile_count()).map(|i| (i, false)).collect();
                return;
            }
        };
        let same = |index: usize| {
            let pairs = self.from.iter().zip(paint.images());
            let same_paint = pairs.clone().all(|(a, b)| {
                match (
                    a.as_ref().and_then(|i| i.tile(index)),
                    b.and_then(|i| i.tile(index)),
                ) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
            });
            same_paint
                && (same_cover
                    || matches!((&self.cover, cover), (Some(a), Some(b)) if a.same_tile(b, index)))
        };
        let changed: Vec<usize> = (0..self.image.tile_count()).filter(|i| !same(*i)).collect();
        for index in changed {
            // (Only what it lies on may have changed.)
            self.behind.insert(index, same_cover);
            let Some(cover) = cover else { continue };
            // Round it, the tiles whose edges take its colours, or took
            // them before.
            let across = i64::from(self.image.tiles_across());
            let (x, y) = (index as i64 % across, index as i64 / across);
            for (dx, dy) in AROUND {
                let beside = (x + dx).rem_euclid(across) + (y + dy).rem_euclid(across) * across;
                let beside = beside as usize;
                let gives = || holds(cover, index, (dx, dy), true);
                if !same_cover || (holds(cover, beside, (-dx, -dy), false) && gives()) {
                    self.behind.entry(beside).or_insert(false);
                }
            }
        }
    }
}

/// How many tiles are laid before asking whether to go on.
const AT_A_TIME: usize = 512;

/// Fewer tiles than this are laid on one thread.
const A_THREAD: usize = 32;

/// The eight places round one.
const AROUND: [(i64, i64); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, 1),
    (-1, 1),
    (1, -1),
];

/// Whether tile `index` has covered (or uncovered) texels close enough to
/// the tile `towards` it for colours to spread from the one to the other.
fn holds(cover: &Coverage, index: usize, towards: (i64, i64), covered: bool) -> bool {
    let tile = TILE as usize;
    let columns = match towards.0 {
        -1 => (1u64 << RINGS) - 1,
        1 => !(u64::MAX >> RINGS),
        _ => u64::MAX,
    };
    let mut rows = match towards.1 {
        -1 => 0..RINGS,
        1 => tile - RINGS..tile,
        _ => 0..tile,
    };
    // A texture whose last tiles are cut off reads on past them.
    let cut = !cover.size().is_multiple_of(TILE);
    let bits = |y: usize| {
        let row = cover.row(index, y);
        if covered { row } else { !row }
    };
    cut || rows.any(|y| bits(y) & columns != 0)
}

/// A tile laid, and for one covered all over, or not at all with nothing
/// covered beside it: which.
type LaidTile = (Tile, Option<bool>);

/// The tiles numbered `part`, laid over the cores when there are many.
fn lay_all(paint: Paint<'_>, cover: Option<&Coverage>, part: &[usize]) -> Vec<LaidTile> {
    let one = |part: &[usize]| -> Vec<LaidTile> {
        part.iter().map(|i| lay_tile(paint, cover, *i)).collect()
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(part.len() / A_THREAD)
        .max(1);
    if threads == 1 {
        return one(part);
    }
    let per = part.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let work: Vec<_> = part
            .chunks(per)
            .map(|part| scope.spawn(move || one(part)))
            .collect();
        work.into_iter()
            .zip(part.chunks(per))
            // A panic here is a bug; that part is laid here instead.
            .flat_map(|(work, part)| work.join().unwrap_or_else(|_| one(part)))
            .collect()
    })
}

/// Tile `index` of `paint` laid over the texels `cover` says, the edges of
/// the UV pieces spread outwards.
fn lay_tile(paint: Paint<'_>, cover: Option<&Coverage>, index: usize) -> LaidTile {
    let across = paint.size().div_ceil(TILE) as usize;
    let whole = paint.size().is_multiple_of(TILE);
    let covers_all = |cover: &Coverage| (0..TILE as usize).all(|y| cover.row(index, y) == u64::MAX);
    let all = whole && cover.is_none_or(covers_all);
    // Painted all over with nothing see-through: the mix as it is.
    if all
        && let Paint::Colour(mix, _) = paint
        && let Some(tile) = mix.tile(index)
        && tile.chunks_exact(4).fold(255, |a, p| a & p[3]) == 255
    {
        return (Arc::clone(tile), None);
    }
    let mut out = vec![0; TILE_BYTES];
    paint.fill(index, &mut out);
    if !whole {
        clear_past_edge(paint.size(), across, index, &mut out);
    }
    if all {
        return (Arc::new(out), Some(true));
    }
    let Some(cover) = cover else {
        return (Arc::new(out), None);
    };
    let tile = TILE as usize;
    let mut window = Window::of(paint, cover, index, across);
    for (y, row) in out.chunks_exact_mut(tile * 4).enumerate() {
        let mut bare = !cover.row(index, y);
        while bare != 0 {
            row[bare.trailing_zeros() as usize * 4 + 3] = 0;
            bare &= bare - 1;
        }
    }
    if window.is_empty() {
        return (Arc::new(out), whole.then_some(false));
    }
    for ring in 0..RINGS {
        window.spread(RINGS - 1 - ring, &paint, &mut out);
    }
    (Arc::new(out), None)
}

/// Clears a tile's texels past the edge of a texture whose size isn't a
/// whole number of tiles.
fn clear_past_edge(size: u32, across: usize, index: usize, out: &mut [u8]) {
    let (x0, y0) = (
        (index % across) as u32 * TILE,
        (index / across) as u32 * TILE,
    );
    for (i, p) in out.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % TILE, i as u32 / TILE);
        if x0 + x >= size || y0 + y >= size {
            p.fill(0);
        }
    }
}

/// Texels across a tile and [`RINGS`] round it.
const WIDE: usize = TILE as usize + 2 * RINGS;

/// A tile with the texels round it: which hold a colour so far, and the
/// colours given to those round it (its own are in the tile itself).
struct Window {
    /// A bit a texel, the leftmost the lowest.
    held: [u128; WIDE],
    /// Those that held one from the start.
    covered: [u128; WIDE],
    given: Vec<[u8; 3]>,
    /// The texture's place of its first texel.
    origin: (i64, i64),
}

/// Where texel (`x`, `y`) of a [`Window`] lies in its tile's bytes, if it
/// isn't round it.
fn own(x: usize, y: usize) -> Option<usize> {
    let inside = |v: &usize| (RINGS..WIDE - RINGS).contains(v);
    (inside(&x) && inside(&y)).then(|| ((y - RINGS) * TILE as usize + x - RINGS) * 4)
}

impl Window {
    fn of(paint: Paint<'_>, cover: &Coverage, index: usize, across: usize) -> Self {
        let tile = TILE as usize;
        let rings = RINGS as i64;
        let (tx, ty) = (index % across, index / across);
        let origin = ((tx * tile) as i64 - rings, (ty * tile) as i64 - rings);
        let whole = paint.size().is_multiple_of(TILE);
        let covered = std::array::from_fn(|y| {
            if !whole {
                // A texture that ends inside its last tiles.
                let at = |x: &usize| cover.at(origin.0 + *x as i64, origin.1 + y as i64);
                return (0..WIDE).filter(at).fold(0, |row, x| row | 1 << x);
            }
            // The texture goes on past its edges.
            let row = |right: usize| {
                let x = (tx + across + right - 1) % across;
                let y = ty * tile + across * tile + y - RINGS;
                let bits = cover.row(y / tile % across * across + x, y % tile);
                u128::from(bits)
            };
            row(0) >> (tile - RINGS)
                | row(1) << RINGS
                | (row(2) & ((1 << RINGS) - 1)) << (tile + RINGS)
        });
        Self {
            held: covered,
            covered,
            given: vec![[0; 3]; WIDE * WIDE],
            origin,
        }
    }

    fn is_empty(&self) -> bool {
        self.held.iter().all(|r| *r == 0)
    }

    /// Gives every texel beside one that holds a colour, up to `margin`
    /// texels outside the tile, the average of those round it.
    fn spread(&mut self, margin: usize, paint: &Paint<'_>, out: &mut [u8]) {
        let before = self.held;
        let size = i64::from(paint.size());
        let whole = size % i64::from(TILE) == 0;
        for y in RINGS - margin..WIDE - RINGS + margin {
            let near = |row: Option<&u128>| row.map_or(0, |r| r | r << 1 | r >> 1);
            let beside = near(y.checked_sub(1).and_then(|y| before.get(y)))
                | near(before.get(y))
                | near(before.get(y + 1));
            let mut ring = beside & !before[y];
            while ring != 0 {
                let x = ring.trailing_zeros() as usize;
                ring &= ring - 1;
                if x < RINGS - margin || x >= WIDE - RINGS + margin {
                    continue;
                }
                // Past the edge of a texture that ends inside this tile.
                let place = (self.origin.0 + x as i64, self.origin.1 + y as i64);
                if !whole && own(x, y).is_some() && (place.0 >= size || place.1 >= size) {
                    continue;
                }
                let colour = self.average(&before, (paint, out), (x, y));
                self.held[y] |= 1 << x;
                match own(x, y) {
                    Some(at) => out[at..at + 3].copy_from_slice(&colour),
                    None => self.given[y * WIDE + x] = colour,
                }
            }
        }
    }

    /// The average of the colours held `before` round (`x`, `y`) of `paint`,
    /// whose tile looks like `tile` so far.
    fn average(
        &self,
        before: &[u128; WIDE],
        (paint, tile): (&Paint<'_>, &[u8]),
        (x, y): (usize, usize),
    ) -> [u8; 3] {
        let mut sum = [0u32; 3];
        let mut n = 0;
        for (dx, dy) in AROUND {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            if nx < 0 || ny < 0 || nx >= WIDE as i64 || ny >= WIDE as i64 {
                continue;
            }
            let (px, py) = (self.origin.0 + nx, self.origin.1 + ny);
            let (nx, ny) = (nx as usize, ny as usize);
            if before[ny] >> nx & 1 == 0 {
                continue;
            }
            let colour = match own(nx, ny) {
                Some(at) => [tile[at], tile[at + 1], tile[at + 2]],
                None if self.covered[ny] >> nx & 1 == 1 => paint.texel(px, py),
                None => self.given[ny * WIDE + nx],
            };
            for (sum, c) in sum.iter_mut().zip(colour) {
                *sum += u32::from(c);
            }
            n += 1;
        }
        sum.map(|v| (v / n.max(1)) as u8)
    }
}

#[cfg(test)]
mod tests;
