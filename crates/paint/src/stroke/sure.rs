//! What is sure of many texels at once, so that a big dab on a dense shape
//! needn't look at each ([decision 0361](../../../../docs/decisions/0361-big-dabs-on-heavy-models.md)):
//! that a stroke covers them as much as it can already, that the camera sees
//! all of a triangle, that all of it lies in the dab's full part. The paint
//! is the same to the byte: where anything is in doubt, each texel is looked
//! at as before.

use super::along::Fade;
use super::ready::Ready;
use super::{Band, DabJob, EDGE_REACH, Piece, StrokeCanvas, View, effects, over, settle};
use crate::TILE;
use crate::brush::{Alignment, Brush, BrushKind, Laying};
use crate::form::Stamp;
use crate::surface::barycentric;
use crate::tip::Tip;
use crate::wrap::Laid;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// How many blocks a tile has across, each [`BLOCK`] texels wide.
const BLOCKS: usize = 4;
const BLOCK: u32 = TILE / BLOCKS as u32;

/// How much the texels of a tile are covered.
#[derive(Debug, Clone)]
pub(super) struct Cover {
    pub(super) texels: Box<[f32]>,
    /// How much every texel of a block is covered at least. Cover only
    /// grows, so what was counted earlier still holds.
    least: [f32; BLOCKS * BLOCKS],
    /// Whether some texel was covered since that was counted.
    stale: bool,
}

impl Cover {
    pub(super) fn new() -> Self {
        Self {
            texels: vec![0.0; (TILE * TILE) as usize].into(),
            least: [0.0; BLOCKS * BLOCKS],
            stale: false,
        }
    }

    /// Its texels, to cover some more.
    #[inline]
    pub(super) fn change(&mut self) -> &mut [f32] {
        self.stale = true;
        &mut self.texels
    }

    fn count(&mut self) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        for (block, least) in self.least.iter_mut().enumerate() {
            let (x, y) = (block % BLOCKS, block / BLOCKS);
            let wide = BLOCK as usize;
            let mut lowest = f32::INFINITY;
            for row in 0..wide {
                let from = (y * wide + row) * TILE as usize + x * wide;
                for v in &self.texels[from..from + wide] {
                    lowest = if *v < lowest { *v } else { lowest };
                }
            }
            *least = lowest;
        }
    }
}

impl Band<'_> {
    /// Whether each texel is to be looked at (only ever in tests).
    #[inline]
    pub(super) fn is_one_by_one(&self) -> bool {
        #[cfg(test)]
        let slowly = self.one_by_one;
        #[cfg(not(test))]
        let slowly = false;
        slowly
    }

    /// Counts how much whole blocks are covered, before a frame's dabs.
    pub(super) fn count_covered(&mut self) {
        for cover in self.coverage.iter_mut().flatten() {
            cover.count();
        }
    }

    /// Whether every texel of the band in `columns` and `rows` is covered by
    /// `most` at least, for all that was counted.
    fn is_covered(&self, columns: (u32, u32), rows: (u32, u32), most: f32) -> bool {
        let last = self.size.saturating_sub(1);
        let rows = (
            rows.0.max(self.rows.start),
            rows.1.min(self.rows.end.saturating_sub(1)).min(last),
        );
        let columns = (columns.0, columns.1.min(last));
        for y in rows.0 / BLOCK..=rows.1 / BLOCK {
            for x in columns.0 / BLOCK..=columns.1 / BLOCK {
                let blocks = BLOCKS as u32;
                let tile = (y / blocks) * self.across + x / blocks;
                let block = (y % blocks) * blocks + x % blocks;
                let covered = (tile as usize)
                    .checked_sub(self.first)
                    .and_then(|t| self.coverage.get(t))
                    .and_then(Option::as_ref)
                    .is_some_and(|c| c.least[block as usize] >= most);
                if !covered {
                    return false;
                }
            }
        }
        true
    }

    /// Whether a dab that lays `most` at most has nothing left to do on
    /// `piece`.
    pub(super) fn is_done(&self, piece: &Piece, most: f32) -> bool {
        self.is_covered(piece.columns, piece.rows, most)
    }
}

/// How far texels just outside a triangle's edges may lie from it, in the
/// widths of a texel there (`visit` holds them back beyond that), and some
/// more, for rounding.
const BESIDE: f32 = 1.6;

/// What is sure of all of a piece's texels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Sure {
    /// The camera sees them.
    pub(super) seen: bool,
    /// They lie in the dab's full part, and nothing takes any of it away.
    pub(super) full: bool,
}

/// How far a move of one world unit goes on a view's screen at most, in
/// points, on a place one unit away.
pub(super) fn spread(view: &View) -> f32 {
    let row = |i: usize| view.view_projection.row(i).truncate().length();
    let size = view.size;
    (row(0) + row(3) * 2.0) * size.x * 0.5 + (row(1) + row(3) * 2.0) * size.y * 0.5
}

/// A triangle, or a block of a big one's texels, with the places at its
/// corners, as weights of the triangle's own: whatever changes evenly over
/// the triangle is most and least at one of them.
pub(super) struct Part<'a> {
    pub(super) piece: &'a Piece,
    corners: [[f32; 3]; 4],
}

/// The most texels a triangle goes over, across or down, to be looked at
/// whole, and the blocks a bigger one is looked at in.
const WHOLE: u32 = 48;
const PART: u32 = 32;

impl<'a> Part<'a> {
    /// All of `piece`.
    pub(super) fn whole(piece: &'a Piece) -> Self {
        let last = [0.0, 0.0, 1.0];
        Self {
            piece,
            corners: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], last, last],
        }
    }

    /// The texels in `piece`'s own columns and rows; `None` for a triangle
    /// without an area, or when none of them belong to it.
    fn block(piece: &'a Piece) -> Option<Self> {
        let ((left, right), (top, bottom)) = (piece.columns, piece.rows);
        let at = |x: u32, y: u32| Vec2::new(x as f32, y as f32);
        let corners = [
            at(left, top),
            at(right + 1, top),
            at(left, bottom + 1),
            at(right + 1, bottom + 1),
        ];
        let beyond = |(on, inside): &(Vec2, Vec2)| {
            let far = |p: &Vec2| (*p - *on).dot(*inside) < -EDGE_REACH - 0.1;
            corners.iter().all(far)
        };
        if piece.edges.iter().any(beyond) {
            return None;
        }
        let weights = corners.map(|p| barycentric(p, piece.texel));
        let [Some(a), Some(b), Some(c), Some(d)] = weights else {
            return None;
        };
        Some(Self {
            piece,
            corners: [a, b, c, d],
        })
    }

    /// `of`, given at the triangle's corners, at this part's.
    fn at<T>(&self, of: [T; 3]) -> [T; 4]
    where
        T: Copy + std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>,
    {
        self.corners
            .map(|w| of[0] * w[0] + of[1] * w[1] + of[2] * w[2])
    }

    /// How far beside it its texels may lie, in the world.
    fn beside(&self) -> f32 {
        self.piece.texel_size * BESIDE
    }

    fn ways<'b>(&self, ready: &'b Ready<'_>) -> &'b [Laid] {
        let (from, count) = self.piece.lay.map_or((0, 0), |lay| lay.ways);
        let ways = ready.ways.get(from as usize..(from + count) as usize);
        ways.unwrap_or_default()
    }

    /// What is sure of it under `ready`'s dab, whose full part is `full`.
    pub(super) fn sure(&self, ready: &Ready<'_>, full: Option<Full>) -> Sure {
        let near = |full: f32| {
            let ways = self.ways(ready).iter();
            let mut ways = ways.map(|way| (way, self.at(way.corners)));
            ways.any(|(way, corners)| lies_within(way, &corners, self.beside(), full))
        };
        Sure {
            seen: self.is_seen(ready),
            full: matches!(self.piece.fade, Fade::None)
                && (self.piece.full || full.is_some_and(|f| near(f.of(self.piece.texel_size)))),
        }
    }

    /// Whether a picture tip surely lays nothing on it.
    pub(super) fn is_blank(&self, ready: &Ready<'_>, stamp: &Stamp<'_>) -> bool {
        let ways = self.ways(ready);
        // (Round a bend a place lies elsewhere in the picture than where the
        // triangle is laid out.)
        let blank = |way: &Laid| {
            way.is_straight() && stamp.is_blank(self.at(way.corners).into_iter(), self.beside())
        };
        !ways.is_empty() && ways.iter().all(blank)
    }

    /// Whether the camera sees every place on it and beside it.
    fn is_seen(&self, ready: &Ready<'_>) -> bool {
        let target = &ready.job.target;
        let Some(on_screen) = self.on_screen(ready) else {
            return false;
        };
        let Some(map) = target.depth.filter(|_| !ready.job.brush.paints_through()) else {
            return true;
        };
        let away = self.at(self.piece.world.map(|p| target.view.distance(p)));
        let far = away.into_iter().fold(f32::NEG_INFINITY, f32::max);
        away.iter().all(|a| a.is_finite()) && map.sees_all(on_screen, far + self.beside())
    }

    /// The box on screen that holds it and its texels just beside it; `None`
    /// when some of it is too near the camera to tell.
    fn on_screen(&self, ready: &Ready<'_>) -> Option<(Vec2, Vec2)> {
        let view = ready.job.target.view;
        let clip = self.at(in_view(self.piece, ready));
        let near = clip.iter().fold(f32::INFINITY, |near, c| near.min(c.w));
        // (Well in front of the camera, or a place beside it is thrown far
        // off.)
        let least = if view.flat { 0.0 } else { self.beside() * 4.0 };
        if near <= least + 1e-3 || !clip.iter().all(|c| c.is_finite()) {
            return None;
        }
        let mut lo = Vec2::INFINITY;
        let mut hi = Vec2::NEG_INFINITY;
        for point in clip {
            let ndc = point.truncate() / point.w;
            let at = Vec2::new(
                (ndc.x + 1.0) * 0.5 * view.size.x,
                (1.0 - ndc.y) * 0.5 * view.size.y,
            );
            (lo, hi) = (lo.min(at), hi.max(at));
        }
        // (Twice as far as a place beside it goes on screen from the nearest
        // corner, for how the view bends that.)
        let room = self.beside() * ready.spread / near * 2.0 + 0.01;
        Some((lo - room, hi + room))
    }
}

/// Goes over the parts of `piece` in the texel rows `rows` that are looked
/// at on their own: all of it, or the blocks of a big one.
pub(super) fn each_part(
    piece: &Piece,
    rows: &std::ops::Range<u32>,
    mut found: impl FnMut(&Part<'_>),
) {
    let (first, last) = (piece.columns, piece.rows);
    if first.1 - first.0 <= WHOLE && last.1 - last.0 <= WHOLE {
        return found(&Part::whole(piece));
    }
    let top = last.0.max(rows.start);
    let Some(bottom) = rows.end.checked_sub(1).map(|end| last.1.min(end)) else {
        return;
    };
    let blocks = |(from, to): (u32, u32)| {
        (from / PART..=to / PART).map(move |n| (from.max(n * PART), to.min(n * PART + PART - 1)))
    };
    if top > bottom {
        return;
    }
    for rows in blocks((top, bottom)) {
        for columns in blocks(piece.columns) {
            let block = Piece {
                columns,
                rows,
                ..*piece
            };
            if let Some(part) = Part::block(&block) {
                found(&part);
            }
        }
    }
}

/// Whether every place between `corners`, and `beside` them, is within
/// `full` of the dab's middle by `way`: how far a place is from there is
/// most at a corner.
fn lies_within(way: &Laid, corners: &[Vec2], beside: f32, full: f32) -> bool {
    let within = |corner: &Vec2| way.distance(*corner) + beside <= full;
    full > 0.0 && way.is_direct() && corners.iter().all(within)
}

/// Whether all of a triangle laid out in `ways` lies within `full` of the
/// dab's middle, texels `texel` across beside it too.
pub(super) fn is_full(ways: &[Laid], texel: f32, full: f32) -> bool {
    // (The shortest way counts, so one is enough.)
    ways.iter()
        .any(|way| lies_within(way, &way.corners, texel * BESIDE, full))
}

/// The part of a dab that covers its texels in full.
#[derive(Debug, Clone, Copy)]
pub(super) struct Full {
    hard: f32,
    radius: f32,
}

impl Full {
    /// Of `job`'s dab, its tip turned by `turn`; `None` for a tip or a way
    /// of laying without such a part.
    pub(super) fn of_dab(job: &DabJob<'_>, turn: f32) -> Option<Self> {
        let brush = &job.brush;
        let radius = job.dab.world_radius;
        let has = job.laying.is_fine() && brush.tip == Tip::Round && brush.is_plain(turn);
        has.then(|| Self {
            hard: brush.hardness.clamp(0.0, 1.0) * radius,
            radius,
        })
    }

    /// How far from its middle every texel `texel` across surely is: as far
    /// as [`crate::brush::edge`] gives 1.
    pub(super) fn of(&self, texel: f32) -> f32 {
        let (ramp, middle) = (self.radius - self.hard, (self.hard + self.radius) * 0.5);
        if middle < texel {
            return 0.0;
        }
        middle - ramp.max(texel) * 0.5 - self.radius * 1e-3
    }
}

/// The triangles a stroke can lay nothing more on: each of their texels has
/// all it can take of a dab as strong. How much of a dab a texel takes, by
/// how it is turned and what hides it, is the same for the whole stroke, so
/// only a stronger one adds to it.
#[derive(Debug, Clone, Default)]
pub(super) struct Spent {
    /// What it was found for: the shape, how it is placed, how it is seen.
    of: Option<(usize, usize, Mat4, View, Laying)>,
    /// How strong a dab each triangle has had all of.
    by: Vec<f32>,
    /// Through a stencil: how many points a world unit was at the dabs it was
    /// found for, at least. The same holds for dabs up to [`NEARER`] times
    /// as near.
    points: f32,
}

/// How much nearer a dab may be to the camera than the one before for what a
/// stencil lets through to stay the same.
const NEARER: f32 = 2.0;

/// What [`Spent`] is found for.
fn seen_as(job: &DabJob<'_>) -> Option<(usize, usize, Mat4, View, Laying)> {
    let target = &job.target;
    let brush = &job.brush;
    // Painting through reaches texels by more than one way.
    let fits = job.laying.is_fine()
        && brush.alignment == Alignment::Wrap
        && !brush.paints_through()
        && !effects::looks_under(brush.kind);
    let shape = std::ptr::from_ref(target.surface) as usize;
    let depth = target.depth.map_or(0, |d| std::ptr::from_ref(d) as usize);
    fits.then_some((shape, depth, target.model, *target.view, job.laying))
}

impl StrokeCanvas {
    /// The triangles `job`'s dab needn't be laid on, with how strong a dab
    /// each has had.
    pub(super) fn spent_for(&self, job: &DabJob<'_>) -> Option<&[f32]> {
        let spent = &self.spent[usize::from(job.dab.mirrored)];
        let of = spent.of.as_ref()?;
        let points = job.dab.radius / job.dab.world_radius.max(1e-9);
        let as_near = points <= spent.points * NEARER * 0.99;
        if self.through.is_some() && !as_near {
            return None;
        }
        (seen_as(job).as_ref() == Some(of)).then_some(&spent.by)
    }

    /// Notes what `ready`'s dab, laid now, leaves nothing more to lay on.
    pub(super) fn spend(&mut self, ready: &Ready<'_>) {
        let job = &ready.job;
        #[cfg(test)]
        if self.one_by_one {
            return;
        }
        // (Dabs of colours of their own lie over each other.)
        if !self.tints.is_empty() {
            return;
        }
        let Some(of) = seen_as(job) else {
            return;
        };
        let spent = &mut self.spent[usize::from(job.dab.mirrored)];
        if spent.of.as_ref() != Some(&of) {
            spent.of = Some(of);
            spent.by.clear();
            spent.by.resize(job.target.surface.triangles().len(), 0.0);
            spent.points = f32::INFINITY;
        }
        spent.points = spent.points.min(ready.points());
        // A stencil's own part in how much a texel takes is the same for
        // every dab only where it is.
        let stencil = self.through.as_ref().map(|t| &t.stencil);
        let steady = |piece: &Piece| {
            stencil.is_none_or(|stencil| {
                Part::whole(piece).on_screen(ready).is_some_and(|(lo, hi)| {
                    let wide = piece.texel_size * ready.points() * NEARER;
                    stencil.is_steady((lo, hi), wide)
                })
            })
        };
        let most = job.dab.strength.clamp(0.0, 1.0);
        for piece in ready.pieces.iter().filter(|p| p.full && steady(p)) {
            let by = &mut spent.by[piece.triangle as usize];
            *by = by.max(most);
        }
        for i in &ready.away {
            spent.by[*i as usize] = f32::INFINITY;
        }
    }
}

/// What a stroke makes of a texel when all of them are covered alike, by
/// what was there: worked out again only where that changes.
struct OneCover<'a> {
    brush: &'a Brush,
    color: [f32; 4],
    amount: f32,
    /// The stroke's own number.
    stroke: u32,
    /// The last texel worked out: what was there, what it becomes, and that
    /// in whole levels if it is the same everywhere.
    last: ([u8; 4], [f32; 4], Option<[u8; 4]>),
}

impl<'a> OneCover<'a> {
    fn new((brush, color): (&'a Brush, [f32; 4]), amount: f32, stroke: u32) -> Self {
        let mut one = Self {
            brush,
            color,
            amount,
            stroke,
            last: Default::default(),
        };
        one.work_out([0; 4]);
        one
    }

    fn work_out(&mut self, was: [u8; 4]) {
        let to = match self.brush.kind {
            BrushKind::Erase => {
                let [r, g, b, a] = was.map(f32::from);
                [r, g, b, a * (1.0 - self.amount)]
            }
            _ => over(was, self.color, self.amount),
        };
        // (Whether any number would do: 0 moves every level that a number
        // moves, the greatest none.)
        let (some, none) = (settle(was, to, 0), settle(was, to, u32::MAX));
        self.last = (was, to, (some == none).then_some(some));
    }

    /// What texel (`x`, `y`) becomes, that was `was`.
    #[inline]
    fn of(&mut self, was: [u8; 4], (x, y): (u32, u32)) -> [u8; 4] {
        if self.last.0 != was {
            self.work_out(was);
        }
        match self.last.2 {
            Some(all) => all,
            None => settle(was, self.last.1, super::noise(x, y, self.stroke)),
        }
    }
}

/// The texels of row `y` that belong to a triangle of `edges`, inside
/// `columns`: from the first up to the one after the last. How far a place
/// lies inside an edge only grows or only falls along a row, so between two
/// that belong to it all do.
pub(super) fn run_of(
    edges: &[(Vec2, Vec2); 3],
    y: u32,
    columns: (u32, u32),
) -> std::ops::Range<u32> {
    let py = y as f32 + 0.5;
    let Some((mut from, last)) = super::row_span(edges, py, columns) else {
        return 0..0;
    };
    let mut end = last + 1;
    let inside = |x: u32| super::within(edges, Vec2::new(x as f32 + 0.5, py));
    while from < end && !inside(from) {
        from += 1;
    }
    while end > from && !inside(end - 1) {
        end -= 1;
    }
    from..end
}

impl Band<'_> {
    /// Whether [`Self::fill`] can lay paint of `brush` here.
    pub(super) fn can_fill(&self, brush: &Brush) -> bool {
        matches!(brush.kind, BrushKind::Paint | BrushKind::Erase)
            && self.tints.is_empty()
            && !self.locked
            && self.rounding.is_some()
    }

    /// How much paint the stencil lets through to all of `part` alike, if it
    /// does; all of it without one.
    pub(super) fn lets_alike(&self, part: &Part<'_>, ready: &Ready<'_>) -> Option<f32> {
        let Some(through) = self.through else {
            return Some(1.0);
        };
        let seen = part.on_screen(ready)?;
        let wide = part.piece.texel_size * ready.points();
        (through.stencil.one_colour(seen, wide)).map(|colour| through.of(colour))
    }

    /// Covers all of `piece`'s texels by `most`, the colour going on as
    /// [`Self::cover_at`] lays it on one.
    pub(super) fn fill(&mut self, piece: &Piece, most: f32, (brush, color): (&Brush, [f32; 4])) {
        let w = most.min(1.0);
        let rows = (
            piece.rows.0.max(self.rows.start).max(self.keep.start),
            (piece.rows.1 + 1)
                .min(self.rows.end)
                .min(self.keep.end)
                .min(self.size),
        );
        if w <= 0.0 || w.is_nan() {
            return;
        }
        let amount = w * brush.flow.clamp(0.0, 1.0);
        let mut lay = OneCover::new((brush, color), amount, self.rounding.unwrap_or(0));
        for y in rows.0..rows.1 {
            let run = run_of(&piece.edges, y, piece.columns);
            let (mut x, end) = (run.start, run.end.min(self.size));
            let row = ((y % TILE) * TILE) as usize;
            // Tile by tile along the row.
            while x < end {
                let until = ((x / TILE + 1) * TILE).min(end);
                let index = ((y / TILE) * self.across + x / TILE) as usize;
                self.fill_row(index, (row, (x, until), y), w, &mut lay);
                x = until;
            }
        }
    }

    /// Covers the texels from column `x` up to `until` of row `y`, which
    /// starts at `row` in tile `index`, by `w`.
    fn fill_row(
        &mut self,
        index: usize,
        (row, (x, until), y): (usize, (u32, u32), u32),
        w: f32,
        lay: &mut OneCover<'_>,
    ) {
        let tile = index - self.first;
        let only = self.only;
        let from = row + (x % TILE) as usize;
        let to = from + (until - x) as usize;
        // Most often a tile is only copied when some texel changes.
        let covered = self.coverage[tile].as_ref();
        if covered.is_some_and(|c| c.texels[from..to].iter().all(|c| *c >= w))
            || only.is_some_and(|area| (x..until).all(|x| !area.holds(x, y)))
        {
            return;
        }
        let base = self.base.tile(index);
        let cover = self.coverage[tile].get_or_insert_with(Cover::new).change();
        let pixels =
            self.tiles[tile].get_or_insert_with(|| std::sync::Arc::new(vec![0; crate::TILE_BYTES]));
        let pixels = std::sync::Arc::make_mut(pixels);
        let row = cover[from..to]
            .iter_mut()
            .zip(pixels[from * 4..].chunks_exact_mut(4));
        for (n, (cover, pixel)) in row.enumerate() {
            let x = x + n as u32;
            if *cover >= w || only.is_some_and(|area| !area.holds(x, y)) {
                continue;
            }
            *cover = w;
            let at = (from + n) * 4;
            let was = base.map_or([0; 4], |t| [t[at], t[at + 1], t[at + 2], t[at + 3]]);
            pixel.copy_from_slice(&lay.of(was, (x, y)));
        }
    }
}

/// `EDGE_REACH` is less than a texel: what [`BESIDE`] counts on.
const _: () = assert!(EDGE_REACH < 1.0);

/// A piece's corners in `ready`'s view.
pub(super) fn in_view(piece: &Piece, ready: &Ready<'_>) -> [Vec4; 3] {
    (piece.world).map(|p: Vec3| ready.job.target.view.view_projection * p.extend(1.0))
}
