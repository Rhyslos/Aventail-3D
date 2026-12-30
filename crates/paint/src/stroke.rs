//! Brush strokes on a shape ([decision 0179](../../../docs/decisions/0179-the-round-brush.md)).
//!
//! **Each dab is painted onto the nearby triangles in texture space:**
//! every texel a triangle covers near the dab is placed on the surface,
//! seen from the camera, and weighed by its distance from the dab's middle
//! on screen. Both sides of a UV seam sit at the same place on the surface,
//! so both are painted and the join doesn't show. Texels hidden from the
//! camera (behind another part of the shape) or facing away are left alone
//! unless the brush paints through.
//!
//! Within one stroke, coverage takes the largest dab weight (paint doesn't
//! pile up where dabs overlap); the stroke is laid on its layer as it was
//! when the stroke began, with the brush's flow.

use crate::brush::{Alignment, Brush, BrushKind, Laying};
use crate::form::Stamp;
use crate::image::{Image, whole};
use crate::surface::PaintSurface;
use crate::tip::TipTexel;
use crate::tip_picture::TipPicture;
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::BTreeSet;

mod along;
mod decal;
mod depth;
pub(crate) mod effects;
mod figures;
mod outline;
mod picture;
mod ready;
mod sure;
mod varied;

pub use decal::decal_image;
pub use depth::DepthMap;
pub use figures::{FigureOn, paint_figure};
pub use outline::Outline;
pub use picture::{Stencil, Through};
use ready::Ready;
pub use ready::ReadyDabs;

/// The camera a stroke is painted through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// World to clip space.
    pub view_projection: Mat4,
    /// The view's size in points.
    pub size: Vec2,
    /// Where the camera is.
    pub eye: Vec3,
    /// Which way it looks (unit length).
    pub forward: Vec3,
    /// Whether it looks flat (orthographic): every ray the same way.
    pub flat: bool,
}

impl View {
    /// Where `world` lands on screen (in points, from the top left) and
    /// its depth, or `None` behind the camera.
    pub fn screen(&self, world: Vec3) -> Option<(Vec2, f32)> {
        let clip = self.view_projection * world.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some((
            Vec2::new(
                (ndc.x + 1.0) * 0.5 * self.size.x,
                (1.0 - ndc.y) * 0.5 * self.size.y,
            ),
            ndc.z,
        ))
    }

    /// The world place seen at `screen` (points) at depth `depth` (as
    /// [`Self::screen`] gives it), or `None` if the camera can't say.
    pub fn unproject(&self, screen: Vec2, depth: f32) -> Option<Vec3> {
        let inverse = self.view_projection.inverse();
        if !inverse.is_finite() || self.size.x <= 0.0 || self.size.y <= 0.0 {
            return None;
        }
        let ndc = Vec3::new(
            screen.x / self.size.x * 2.0 - 1.0,
            1.0 - screen.y / self.size.y * 2.0,
            depth,
        );
        let world = inverse * ndc.extend(1.0);
        (world.w.abs() > 1e-12).then(|| world.truncate() / world.w)
    }

    /// The same view with `room` points more on every side: what it shows at
    /// a spot, that shows as much further across and down.
    pub fn with_room(&self, room: Vec2) -> Self {
        let size = self.size + room * 2.0;
        let less = self.size / size;
        let squeezed = Mat4::from_scale(Vec3::new(less.x, less.y, 1.0));
        Self {
            view_projection: squeezed * self.view_projection,
            size,
            ..*self
        }
    }

    /// The view as it looks in the space of a shape placed by `model`: what
    /// it sees of the shape there is what this sees of it in the world.
    /// `None` for a shape squeezed flat.
    pub fn in_space_of(&self, model: &Mat4) -> Option<Self> {
        let inverse = model.inverse();
        Some(Self {
            view_projection: self.view_projection * *model,
            size: self.size,
            eye: inverse.transform_point3(self.eye),
            forward: inverse.transform_vector3(self.forward).try_normalize()?,
            flat: self.flat,
        })
        .filter(|v| v.view_projection.is_finite() && v.eye.is_finite())
    }

    /// How far `world` is from the camera along the way it looks.
    pub fn distance(&self, world: Vec3) -> f32 {
        (world - self.eye).dot(self.forward)
    }

    /// The way from `world` towards the camera (unit length).
    pub fn toward_camera(&self, world: Vec3) -> Vec3 {
        if self.flat {
            -self.forward
        } else {
            (self.eye - world).normalize_or_zero()
        }
    }
}

/// Where effect brushes take their colours from (decision 0186), set for a
/// stroke.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Source {
    /// Nothing more: the brush's own colour, or the texel itself.
    #[default]
    Own,
    /// The picture laid over the view (projection).
    Stencil(std::sync::Arc<Stencil>),
    /// The texel this many texels away (clone).
    Offset(i32, i32),
    /// The same on a texture that tiles: past its edge, from the other side.
    Around(i32, i32),
}

/// The layer image a stroke paints into, with how much each texel the
/// stroke has covered so far.
#[derive(Debug, Clone)]
pub struct StrokeCanvas {
    base: Image,
    out: Image,
    /// How much each texel is covered, tile by tile (none for a tile the
    /// stroke hasn't reached).
    coverage: Vec<Option<sure::Cover>>,
    /// Where effect brushes take colours from.
    source: Source,
    /// The stencil the stroke is painted through
    /// ([decision 0353](../../../docs/decisions/0353-stencils-and-decals.md)).
    through: Option<Through>,
    /// What a smudge carries, picked up as it goes.
    carried: effects::Carried,
    /// How many dabs brushes that look under them have laid.
    dabs: u32,
    /// Which way its stroke lands, for how it rounds colours and how dabs
    /// flat on the texture are laid.
    laying: Laying,
    /// The stroke's own number ([`Brush::seed`]).
    seed: u32,
    /// The texel rows the stroke may change: all, or one trim row's
    /// (decision 0202).
    keep: std::ops::Range<u32>,
    /// The texels it may change, if it stays on a part of the model
    /// ([decision 0354](../../../docs/decisions/0354-paint-only-here.md)).
    only: Option<std::sync::Arc<crate::Area>>,
    /// Whether the see-through part of the layer is locked: only colours
    /// change, by as much as on opaque paint.
    locked: bool,
    /// What the seam blend brush pulls texels near seams towards
    /// (decision 0294).
    seams: Option<crate::seam_brush::SeamPulls>,
    /// The UV pieces its texels lie on, for brushes that mix a texel with
    /// those round it.
    pieces: Option<std::sync::Arc<crate::PieceMap>>,
    /// The picture a [`crate::Tip::Picture`] brush paints with.
    tip: Option<std::sync::Arc<TipPicture>>,
    /// The stroke's own colour at each texel it covers, tile by tile, for
    /// one whose dabs have colours of their own; empty for any other.
    tints: Vec<Option<Tints>>,
    /// The triangles it can lay nothing more on, for the dabs of each side
    /// when mirroring.
    spent: [sure::Spent; 2],
    /// Whether every texel is looked at, as if nothing were sure of any
    /// ([`sure`]): what the tests hold the quick way to.
    #[cfg(test)]
    pub(crate) one_by_one: bool,
}

/// A tile's texels' own colours, 0 to 255 each.
type Tints = Box<[[f32; 3]]>;

impl StrokeCanvas {
    /// A stroke on `image` as it is now.
    pub fn new(image: Image) -> Self {
        Self {
            out: image.clone(),
            coverage: vec![None; image.tile_count()],
            base: image,
            source: Source::Own,
            through: None,
            carried: Default::default(),
            dabs: 0,
            laying: Laying::default(),
            seed: 0,
            keep: 0..u32::MAX,
            only: None,
            locked: false,
            seams: None,
            pieces: None,
            tip: None,
            tints: Vec::new(),
            spent: Default::default(),
            #[cfg(test)]
            one_by_one: false,
        }
    }

    /// What stands in for it while it is painted elsewhere: its picture as it
    /// is now, and its tip's. Nothing is to be painted on it.
    pub fn stand_in(&self) -> Self {
        Self {
            tip: self.tip.clone(),
            ..Self::new(self.out.clone())
        }
    }

    /// Takes away all the stroke has painted, to paint it anew.
    pub fn begin_again(&mut self) {
        self.out = self.base.clone();
        self.coverage.iter_mut().for_each(|c| *c = None);
        self.tints.iter_mut().for_each(|t| *t = None);
        self.carried = Default::default();
        self.dabs = 0;
        self.spent = Default::default();
    }

    /// Ends the stroke and begins another on what it painted.
    pub fn go_on_from_here(&mut self) {
        self.base = self.out.clone();
        self.begin_again();
    }

    /// Which way its stroke lands, and the stroke's own number.
    pub fn set_laying(&mut self, laying: Laying, seed: u32) {
        self.laying = laying;
        self.seed = seed;
    }

    /// Which way its stroke lands.
    pub(crate) fn laying(&self) -> Laying {
        self.laying
    }

    /// Whether the stroke has changed any texel.
    pub fn has_changed(&self) -> bool {
        self.coverage.iter().any(Option::is_some)
    }

    /// Tells a stroke that mixes texels with those round them (blur, blend
    /// and smudge) which UV piece each lies on: only those of the same
    /// piece are taken in ([decision 0335](../../../docs/decisions/0335-paint-is-never-lost.md)).
    /// A map of another size is ignored.
    pub fn set_pieces(&mut self, pieces: std::sync::Arc<crate::PieceMap>) {
        self.pieces = Some(pieces).filter(|p| p.size() == self.base.size());
    }

    /// Sets the picture a [`crate::Tip::Picture`] brush paints with; without
    /// one it paints round ([decision 0349](../../../docs/decisions/0349-better-brushes.md)).
    pub fn set_tip(&mut self, tip: Option<std::sync::Arc<TipPicture>>) {
        self.tip = tip;
    }

    /// Readies it for dabs of `brush`: those with colours of their own need
    /// room to keep them.
    fn ready_for(&mut self, brush: &Brush) {
        if self.tints.is_empty() && has_tints(brush) {
            self.tints = vec![None; self.base.tile_count()];
        }
    }

    /// Gives a seam blend stroke the shape it paints, with its seams
    /// ([decision 0294](../../../docs/decisions/0294-seam-blend-brush.md)).
    pub fn set_seams(&mut self, shape: std::sync::Arc<crate::SeamBrushShape>) {
        self.seams = Some(crate::seam_brush::SeamPulls::new(shape));
    }

    /// Readies the seams near a seam blend dab at `centre` reaching
    /// `radius` (in the shape's own space) before it is painted: their
    /// texels' pulls across the seam, from the layer as the stroke began.
    /// Whether any seam is under the dab (false without a shape).
    pub fn reach_seams(&mut self, centre: Vec3, radius: f32) -> bool {
        match &mut self.seams {
            Some(seams) => seams.reach(&self.base, centre, radius),
            None => false,
        }
    }

    /// Keeps the stroke to texel rows `rows` (one trim row's, decision
    /// 0202), or (`None`) lets it reach every row.
    pub fn keep_to_rows(&mut self, rows: Option<std::ops::Range<u32>>) {
        self.keep = rows.unwrap_or(0..u32::MAX);
        self.spent = Default::default();
    }

    /// Keeps the stroke to the texels of `area`, or (`None`) lets it reach
    /// all. An area of another size is ignored.
    pub fn stay_on(&mut self, area: Option<std::sync::Arc<crate::Area>>) {
        self.only = area.filter(|a| a.size() == self.base.size());
        self.spent = Default::default();
    }

    /// Locks the layer's see-through part for this stroke
    /// ([`crate::Layer::locked`]).
    pub fn lock(&mut self, locked: bool) {
        self.locked = locked;
        self.spent = Default::default();
    }

    /// Sets where effect brushes take colours from, for this stroke.
    pub fn set_source(&mut self, source: Source) {
        self.source = source;
    }

    /// Has the stroke painted through a stencil, whatever its brush does.
    pub fn set_through(&mut self, through: Option<Through>) {
        self.through = through;
        self.spent = Default::default();
    }

    /// The image with the stroke so far.
    pub fn image(&self) -> &Image {
        &self.out
    }

    /// The tiles the stroke has reached so far.
    pub fn touched(&self) -> BTreeSet<usize> {
        (self.coverage.iter().enumerate())
            .filter_map(|(i, c)| c.is_some().then_some(i))
            .collect()
    }

    /// Covers texel (`x`, `y`) by `weight` (0 to 1) with `brush`: kept if
    /// the stroke already covered it more.
    pub fn cover(&mut self, x: u32, y: u32, weight: f32, brush: &Brush) {
        self.cover_at(x, y, weight, brush, None);
    }

    /// [`cover`](Self::cover) in `color` (0 to 255 each) in place of the
    /// brush's own.
    pub(crate) fn cover_in(
        &mut self,
        (x, y): (u32, u32),
        weight: f32,
        brush: &Brush,
        color: [f32; 4],
    ) {
        let rows = self.out.tiles_across();
        self.ready_for(brush);
        self.band(0..rows)
            .cover_at(x, y, weight, (brush, color), None);
    }

    /// The picture its brush paints with.
    pub fn tip_picture(&self) -> Option<std::sync::Arc<TipPicture>> {
        self.tip.clone()
    }

    /// [`cover`](Self::cover) for a texel seen at `screen` (for
    /// projection; `None` when painting flat).
    /// At `screen`: where it is, and how many screen points across.
    pub fn cover_at(
        &mut self,
        x: u32,
        y: u32,
        weight: f32,
        brush: &Brush,
        screen: Option<(Vec2, f32)>,
    ) {
        let rows = self.out.tiles_across();
        self.ready_for(brush);
        let color = brush.color.map(f32::from);
        self.band(0..rows)
            .cover_at(x, y, weight, (brush, color), screen);
    }

    /// Tile rows `rows` of the canvas, to change on their own.
    fn band(&mut self, rows: std::ops::Range<u32>) -> Band<'_> {
        let across = self.out.tiles_across() as usize;
        let size = self.out.size();
        let first = (rows.start as usize * across).min(self.coverage.len());
        let end = (rows.end as usize * across).clamp(first, self.coverage.len());
        Band {
            first,
            tiles: &mut self.out.tiles_mut()[first..end],
            coverage: &mut self.coverage[first..end],
            tints: match self.tints.is_empty() {
                true => &mut [],
                false => &mut self.tints[first..end],
            },
            tip: self.tip.as_deref(),
            base: &self.base,
            source: &self.source,
            through: self.through.as_ref(),
            look: None,
            #[cfg(test)]
            one_by_one: self.one_by_one,
            rounding: self.laying.is_fine().then_some(self.seed),
            size,
            across: across as u32,
            rows: rows.start * crate::TILE..rows.end * crate::TILE,
            keep: self.keep.clone(),
            only: self.only.as_deref(),
            locked: self.locked,
            seams: self.seams.as_ref(),
        }
    }

    /// The canvas split into bands of whole tile rows, `bounds` apart
    /// (tile rows, rising, from 0 to the last), each changed on its own:
    /// several threads can paint a big dab at once (decision 0188).
    fn bands(&mut self, bounds: &[u32]) -> Vec<Band<'_>> {
        let across = self.out.tiles_across() as usize;
        let size = self.out.size();
        let mut tiles = self.out.tiles_mut();
        let mut coverage = self.coverage.as_mut_slice();
        let mut tints = self.tints.as_mut_slice();
        let mut out = Vec::new();
        for pair in bounds.windows(2) {
            let rows = pair[1].saturating_sub(pair[0]) as usize;
            let count = (rows * across).min(tiles.len());
            let (t, rest) = std::mem::take(&mut tiles).split_at_mut(count);
            tiles = rest;
            let (c, rest) = std::mem::take(&mut coverage).split_at_mut(count);
            coverage = rest;
            let own = count.min(tints.len());
            let (own, rest) = std::mem::take(&mut tints).split_at_mut(own);
            tints = rest;
            out.push(Band {
                first: pair[0] as usize * across,
                tiles: t,
                coverage: c,
                tints: own,
                tip: self.tip.as_deref(),
                base: &self.base,
                source: &self.source,
                through: self.through.as_ref(),
                look: None,
                #[cfg(test)]
                one_by_one: self.one_by_one,
                rounding: self.laying.is_fine().then_some(self.seed),
                size,
                across: across as u32,
                rows: pair[0] * crate::TILE..pair[1] * crate::TILE,
                keep: self.keep.clone(),
                only: self.only.as_deref(),
                locked: self.locked,
                seams: self.seams.as_ref(),
            });
        }
        out
    }
}

/// Some whole tile rows of a [`StrokeCanvas`], painted on their own.
struct Band<'a> {
    /// The index of its first tile.
    first: usize,
    tiles: &'a mut [Option<crate::Tile>],
    coverage: &'a mut [Option<sure::Cover>],
    /// The stroke's own colours, if its dabs have any; else empty.
    tints: &'a mut [Option<Tints>],
    /// The tip's picture.
    tip: Option<&'a TipPicture>,
    base: &'a Image,
    source: &'a Source,
    /// The stencil it is painted through.
    through: Option<&'a Through>,
    /// How that is read for texels as wide as the last one.
    look: Option<picture::Look>,
    #[cfg(test)]
    one_by_one: bool,
    /// The stroke's number, when weak paint gets to its colour (decision
    /// 0337).
    rounding: Option<u32>,
    /// The image's size, in pixels.
    size: u32,
    /// Tiles in a row.
    across: u32,
    /// The texel rows it holds.
    rows: std::ops::Range<u32>,
    /// The texel rows the stroke may change.
    keep: std::ops::Range<u32>,
    /// The texels it may change, if not all.
    only: Option<&'a crate::Area>,
    /// Whether the see-through part is locked.
    locked: bool,
    seams: Option<&'a crate::seam_brush::SeamPulls>,
}

impl Band<'_> {
    /// How much the stroke has covered texel (`x`, `y`) so far (0 outside
    /// the band).
    fn covered(&self, x: u32, y: u32) -> f32 {
        let index = ((y / crate::TILE) * self.across + x / crate::TILE) as usize;
        let at = ((y % crate::TILE) * crate::TILE + x % crate::TILE) as usize;
        index
            .checked_sub(self.first)
            .and_then(|t| self.coverage.get(t))
            .and_then(Option::as_ref)
            .map_or(0.0, |c| c.texels[at])
    }

    /// Which of the band's tiles holds texel (`x`, `y`), and where in it;
    /// `None` for one the stroke may not change here.
    fn place(&self, (x, y): (u32, u32)) -> Option<(usize, usize)> {
        if x >= self.size || !self.rows.contains(&y) || !self.keep.contains(&y) {
            return None;
        }
        if self.only.is_some_and(|area| !area.holds(x, y)) {
            return None;
        }
        let tile = (((y / crate::TILE) * self.across + x / crate::TILE) as usize)
            .checked_sub(self.first)
            .filter(|t| *t < self.tiles.len())?;
        Some((
            tile,
            ((y % crate::TILE) * crate::TILE + x % crate::TILE) as usize,
        ))
    }

    /// Texel `now` as a stroke is mixed with it: as it is, or, on a layer
    /// whose see-through part is locked, as if it were opaque; `None` where
    /// nothing is painted there.
    fn under(&self, now: [u8; 4]) -> Option<[u8; 4]> {
        match (self.locked, now) {
            (false, _) => Some(now),
            (true, [.., 0]) => None,
            (true, [r, g, b, _]) => Some([r, g, b, 255]),
        }
    }

    /// `to`, mixed with [`Self::under`] of `now`, with as much there as
    /// there was if that is locked.
    fn kept(&self, now: [u8; 4], to: [f32; 4]) -> [f32; 4] {
        if self.locked {
            [to[0], to[1], to[2], f32::from(now[3])]
        } else {
            to
        }
    }

    /// How much paint the stencil, if there is one, lets through to texel
    /// (`x`, `y`), seen at `screen` as [`StrokeCanvas::cover_at`] has it.
    fn lets(&mut self, (x, y): (u32, u32), screen: Option<(Vec2, f32)>) -> f32 {
        let Some(through) = self.through else {
            return 1.0;
        };
        if let Some((at, wide)) = screen {
            let look = match self.look.take() {
                Some(look) if look.is_for(wide) => look,
                _ => through.stencil.look(wide),
            };
            let look = self.look.insert(look);
            return through.of(through.stencil.seen(at, look));
        }
        let size = self.size as f32;
        let uv = Vec2::new((x as f32 + 0.5) / size, 1.0 - (y as f32 + 0.5) / size);
        through.lets(screen, uv, 1.0 / size)
    }

    /// How much each texel of `tile` is covered.
    fn cover_of(&mut self, tile: usize) -> &mut [f32] {
        self.coverage[tile]
            .get_or_insert_with(sure::Cover::new)
            .change()
    }

    fn set(&mut self, tile: usize, at: usize, pixel: [u8; 4]) {
        let pixels =
            self.tiles[tile].get_or_insert_with(|| std::sync::Arc::new(vec![0; crate::TILE_BYTES]));
        std::sync::Arc::make_mut(pixels)[at * 4..at * 4 + 4].copy_from_slice(&pixel);
    }

    /// A number for a texel and the stroke, for [`settle`].
    fn noise(&self, (x, y): (u32, u32)) -> u32 {
        noise(x, y, self.rounding.unwrap_or(0))
    }

    /// [`StrokeCanvas::cover_at`] within the band (texels outside it are
    /// left alone).
    fn cover_at(
        &mut self,
        x: u32,
        y: u32,
        weight: f32,
        (brush, color): (&Brush, [f32; 4]),
        screen: Option<(Vec2, f32)>,
    ) {
        let size = self.size;
        if weight <= 0.0 {
            return;
        }
        let Some((tile, at)) = self.place((x, y)) else {
            return;
        };
        // Away from every seam the seam blend brush does nothing, and
        // leaves the texel uncovered for a dab that reaches a seam later.
        let pull = match brush.kind {
            BrushKind::SeamBlend => match self.seams.and_then(|s| s.at(x, y)) {
                Some(pull) => Some(pull),
                None => return,
            },
            _ => None,
        };
        let was = self.base.pixel(x, y);
        let Some(base) = self
            .under(was)
            .filter(|_| !self.locked || brush.kind != BrushKind::Erase)
        else {
            return;
        };
        let mut w = weight.min(1.0);
        if self.through.is_some() {
            // The stencil only takes paint away, so a texel that already
            // has this much needn't be looked up in it.
            let has = self.coverage[tile].as_ref().map_or(0.0, |c| c.texels[at]);
            if w <= has && (self.tints.is_empty() || brush.kind != BrushKind::Paint) {
                return;
            }
            w *= self.lets((x, y), screen);
            if w <= 0.0 {
                return;
            }
        }
        let before = self.coverage[tile].as_ref().map_or(0.0, |c| c.texels[at]);
        let mut color = color;
        if self.tints.is_empty() || brush.kind != BrushKind::Paint {
            if w <= before {
                return;
            }
        } else {
            // Dabs of different colours: the last lies on top.
            let tints = self.tints[tile]
                .get_or_insert_with(|| vec![[0.0; 3]; (crate::TILE * crate::TILE) as usize].into());
            let left = before * (1.0 - w);
            for (c, tint) in tints[at].iter_mut().enumerate() {
                *tint = (*tint * left + color[c] * w) / (left + w);
                color[c] = *tint;
            }
            w = w.max(before);
        }
        self.cover_of(tile)[at] = w;
        let amount = w * brush.flow.clamp(0.0, 1.0);
        let size_f = size as f32;
        let pixel = match brush.kind {
            BrushKind::Paint => over(base, color, amount),
            BrushKind::Erase => {
                let [r, g, b, a] = base.map(f32::from);
                [r, g, b, a * (1.0 - amount)]
            }
            // These look at all that lies under a dab ([`effects`]).
            BrushKind::Smudge | BrushKind::Blur | BrushKind::Blend => return,
            BrushKind::HueShift => {
                let [r, g, b, a] = base;
                let [h, s, v] = crate::palette::to_hsv([r, g, b]);
                let [r, g, b] = crate::palette::from_hsv([h + brush.hue_shift, s, v]);
                mix(base, [r, g, b, a], amount)
            }
            BrushKind::Projection => {
                let colour = match (self.source, screen) {
                    (Source::Stencil(stencil), Some((at, wide))) => stencil.at_screen(at, wide),
                    (Source::Stencil(stencil), None) => {
                        let at =
                            Vec2::new((x as f32 + 0.5) / size_f, 1.0 - (y as f32 + 0.5) / size_f);
                        stencil.at_uv(at, 1.0 / size_f)
                    }
                    _ => [0; 4],
                };
                over(base, colour.map(f32::from), amount)
            }
            BrushKind::Clone => match self.source {
                Source::Offset(dx, dy) => {
                    let (sx, sy) = (x as i64 + *dx as i64, y as i64 + *dy as i64);
                    if sx < 0 || sy < 0 || sx >= size as i64 || sy >= size as i64 {
                        return;
                    }
                    mix(base, self.base.pixel(sx as u32, sy as u32), amount)
                }
                Source::Around(dx, dy) => {
                    let at = |v: u32, by: i32| {
                        (i64::from(v) + i64::from(by)).rem_euclid(i64::from(size)) as u32
                    };
                    mix(base, self.base.pixel(at(x, *dx), at(y, *dy)), amount)
                }
                _ => return,
            },
            BrushKind::SeamBlend => match pull {
                Some((colour, strength)) => mix(base, colour, amount * strength),
                None => return,
            },
        };
        let pixel = self.kept(was, pixel);
        let pixel = match self.rounding {
            Some(_) => settle(was, pixel, self.noise((x, y))),
            None => pixel.map(whole),
        };
        self.set(tile, at, pixel);
    }
}

/// Whether the dabs of `brush` have colours of their own.
pub(crate) fn has_tints(brush: &Brush) -> bool {
    brush.kind == BrushKind::Paint && brush.form.vary.has_colours()
}

/// A steady number for texel (`x`, `y`) and a stroke.
fn noise(x: u32, y: u32, stroke: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1)
        ^ y.wrapping_mul(0x85EB_CA77)
        ^ stroke.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ h >> 16
}

/// `to` in whole levels, from `base`. A change too weak for a whole level
/// would be rounded away however often it is laid, and weak paint would
/// stop short of its colour: so it moves some of the texels by one, as
/// many as make up the change on average, others each stroke (`noise`).
fn settle(base: [u8; 4], to: [f32; 4], noise: u32) -> [u8; 4] {
    let mut out = [0; 4];
    for (c, out) in out.iter_mut().enumerate() {
        let to = to[c].clamp(0.0, 255.0);
        *out = whole(to);
        let by = to - f32::from(base[c]);
        if *out == base[c] && by.abs() > 1e-3 {
            // Another number for each channel: grey stays grey on average.
            let chance = (noise.rotate_left(c as u32 * 8) >> 16) as f32 / 65_536.0;
            if chance < by.abs() {
                *out = if by > 0.0 { base[c] + 1 } else { base[c] - 1 };
            }
        }
    }
    out
}

/// A colour multiplied by its coverage, 0 to 1.
pub(crate) fn premultiplied(p: [u8; 4]) -> Vec4 {
    let a = f32::from(p[3]) / 255.0;
    Vec4::new(
        f32::from(p[0]) * a,
        f32::from(p[1]) * a,
        f32::from(p[2]) * a,
        a,
    )
}

/// [`premultiplied`] undone.
pub(crate) fn straight(p: Vec4) -> [f32; 4] {
    if p.w <= 1e-6 {
        return [0.0; 4];
    }
    [p.x / p.w, p.y / p.w, p.z / p.w, p.w * 255.0]
}

/// `base` moved toward `target` by `amount`, colour and coverage alike
/// (mixed premultiplied, so empty texels don't bring their colour).
fn mix(base: [u8; 4], target: [u8; 4], amount: f32) -> [f32; 4] {
    let t = amount.clamp(0.0, 1.0);
    let (ba, ta) = (base[3] as f32 / 255.0, target[3] as f32 / 255.0);
    let a = ba + (ta - ba) * t;
    if a <= 0.0 {
        return [0.0; 4];
    }
    let mut out = [0.0; 4];
    for c in 0..3 {
        let p = base[c] as f32 * ba + (target[c] as f32 * ta - base[c] as f32 * ba) * t;
        out[c] = p / a;
    }
    out[3] = a * 255.0;
    out
}

/// `color` laid over `base` by `amount` (straight alpha).
fn over(base: [u8; 4], color: [f32; 4], amount: f32) -> [f32; 4] {
    let sa = color[3] / 255.0 * amount.clamp(0.0, 1.0);
    let da = base[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return [0.0; 4];
    }
    let mut out = [0.0; 4];
    for c in 0..3 {
        out[c] = (color[c] * sa + base[c] as f32 * da * (1.0 - sa)) / out_a;
    }
    out[3] = out_a * 255.0;
    out
}

/// One dab of a stroke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dab {
    /// Its middle on screen, in points.
    pub screen: Vec2,
    /// Its middle on the surface, in the world.
    pub world: Vec3,
    /// Its radius on screen, in points.
    pub radius: f32,
    /// Its radius on the surface, in world units (centimetres).
    pub world_radius: f32,
    /// How strongly it covers, 0 to 1 (pen pressure on the flow,
    /// decision 0184; 1 for a mouse).
    pub strength: f32,
    /// Which way the stroke goes on screen, in radians (tips that follow
    /// the stroke turn to it, decision 0185), for a dab seen from the
    /// camera or without a `way`.
    pub angle: f32,
    /// Which way the stroke goes along the surface, in the world, for a
    /// dab laid on the surface or the texture (decision 0333); zero when
    /// it isn't known.
    pub way: Vec3,
    /// Its number in the stroke, for tips that scatter.
    pub seed: u32,
    /// How the pen leans, along the stroke and across it (0 upright, 1
    /// flat), for tips of bristles.
    pub lean: Vec2,
    /// Whether it is mirror painting's other side.
    pub mirrored: bool,
    /// How far the stroke had gone, in the brush's radii
    /// ([`crate::tip::gone_on`]), for a dry brush's streaks.
    pub gone: f32,
    /// How it grows from the stroke, for a brush whose dabs do
    /// ([`Brush::growing`]).
    pub sprout: crate::Sprout,
}

/// What a dab paints on: the shape's surface, which of its material slots
/// belong to the texture set, how it is placed in the world, and the
/// camera.
#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    /// The shape.
    pub surface: &'a PaintSurface,
    /// The material slots painted (those whose material owns the
    /// texture set).
    pub slots: &'a [u32],
    /// Shape space to the world.
    pub model: Mat4,
    /// The camera.
    pub view: &'a View,
    /// What the camera sees, to leave hidden texels alone.
    pub depth: Option<&'a DepthMap>,
}

/// How far outside a triangle (in texels) a texel is still painted, so
/// the texels along a UV piece's edge are painted too.
const EDGE_REACH: f32 = 0.75;

/// Dabs covering more texels than this are painted on several threads
/// (decision 0188): fewer aren't worth starting threads for.
const TEXELS_A_THREAD: u64 = 16_384;

/// One triangle a dab reaches, ready to paint: in the world and in texel
/// space, which way it faces, and the texel box to go over.
#[derive(Clone, Copy)]
struct Piece {
    /// Its number on the shape.
    triangle: u32,
    /// Whether all of it lies in the dab's full part ([`sure::is_full`]).
    full: bool,
    world: [Vec3; 3],
    normal: Vec3,
    texel: [Vec2; 3],
    edges: [(Vec2, Vec2); 3],
    /// The first and last texel column and row.
    columns: (u32, u32),
    rows: (u32, u32),
    /// How wide a texel is on it, in the world.
    texel_size: f32,
    /// How it lies along the surface, for a dab measured there.
    lay: Option<along::Lay>,
    /// How it fades where it turns from the camera.
    fade: along::Fade,
}

/// One dab to paint: what on, with which brush, and where.
#[derive(Debug, Clone, Copy)]
pub struct DabJob<'a> {
    /// What it paints on.
    pub target: Target<'a>,
    /// The brush (its radius as painted).
    pub brush: Brush,
    /// The dab.
    pub dab: Dab,
    /// Which way of working out where it lands (decision 0333).
    pub laying: Laying,
}

/// Paints one dab of `brush` on `canvas`. A big dab is shared out over
/// the processor's cores, each painting its own rows of tiles.
pub fn paint_dab(canvas: &mut StrokeCanvas, target: &Target<'_>, brush: &Brush, dab: &Dab) {
    paint_dabs(
        canvas,
        &[DabJob {
            target: *target,
            brush: *brush,
            dab: *dab,
            laying: Laying::default(),
        }],
    );
}

/// Paints `jobs` on `canvas`, in order, as [`paint_dab`] would one by
/// one, sharing the work out over the processor's cores (see
/// [`ReadyDabs::paint`]).
pub fn paint_dabs(canvas: &mut StrokeCanvas, jobs: &[DabJob<'_>]) {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    paint_dabs_on(canvas, jobs, cores);
}

/// [`paint_dab`] on at most `cores` threads.
#[cfg(test)]
fn paint_dab_on(
    canvas: &mut StrokeCanvas,
    target: &Target<'_>,
    brush: &Brush,
    dab: &Dab,
    cores: usize,
) {
    let job = DabJob {
        target: *target,
        brush: *brush,
        dab: *dab,
        laying: Laying::default(),
    };
    paint_dabs_on(canvas, &[job], cores);
}

/// The triangles a dab reaches, ready to paint, on a texture `size`
/// texels across.
fn pieces_of(job: &DabJob<'_>, size: f32) -> (Vec<Piece>, f32) {
    let (target, dab) = (&job.target, &job.dab);
    let Some(inverse) = Some(target.model.inverse()).filter(|m| m.is_finite()) else {
        return (Vec::new(), 0.0);
    };
    let scale = target
        .model
        .to_scale_rotation_translation()
        .0
        .abs()
        .max_element()
        .max(1e-6);
    let mirrored = target.model.determinant() < 0.0;
    let centre = inverse.transform_point3(dab.world);
    let mut near = Vec::new();
    target
        .surface
        .near(centre, dab.world_radius / scale * 1.05, &mut near);
    // How far it reaches goes by how wide the texels are there.
    let widest = |near: &[usize]| {
        let of = |i: &usize| {
            let t = &target.surface.triangles()[*i];
            let world = t.points.map(|p| target.model.transform_point3(p));
            texel_size(&world, &t.uvs.map(|uv| uv * size))
        };
        near.iter().map(of).fold(0.0f32, f32::max)
    };
    let far = reach_of(
        job,
        if job.laying.is_fine() {
            widest(&near)
        } else {
            0.0
        },
    );
    let further = far / dab.world_radius.max(1e-9);
    if further > 1.05 {
        near.clear();
        target.surface.near(centre, far / scale * 1.05, &mut near);
    }
    // A dab seen from the camera stretches on a surface turned away, up to
    // where turned surfaces stop taking paint (a fifth facing): where the
    // surface under it turns away, it may reach that much further
    // (decision 0217).
    let toward = target.view.toward_camera(dab.world);
    let stretch = if job.brush.alignment == Alignment::Camera {
        let least = near
            .iter()
            .map(|i| {
                let t = &target.surface.triangles()[*i];
                let n = target.model.transform_vector3(t.normal).normalize_or_zero();
                n.dot(toward).abs()
            })
            .fold(1.0f32, f32::min);
        1.0 / least.max(0.2)
    } else {
        1.0
    };
    if stretch > 1.05 {
        near.clear();
        target
            .surface
            .near(centre, far * stretch / scale * 1.05, &mut near);
    }
    let mut pieces = Vec::new();
    for i in near {
        let t = &target.surface.triangles()[i];
        if !target.slots.contains(&t.slot) {
            continue;
        }
        let world = t.points.map(|p| target.model.transform_point3(p));
        let mut normal = (world[1] - world[0])
            .cross(world[2] - world[0])
            .normalize_or_zero();
        if mirrored {
            normal = -normal;
        }
        // A triangle facing away at its three corners faces away all
        // over (unless painting through): nothing to paint there.
        if !job.brush.paints_through()
            && world
                .iter()
                .all(|p| normal.dot(target.view.toward_camera(*p)) <= 0.0)
        {
            continue;
        }
        let fade = (!job.brush.paints_through()).then(|| match (job.laying, job.brush.alignment) {
            (Laying::Straight, _) => along::Fade::Facets,
            // Seen from the camera, turned surfaces take less, as they
            // always did, but evenly round a curve (decision 0333).
            (_, Alignment::Camera) => along::Fade::Turned(along::smooth(target, i, normal)),
            _ => along::fade_of(target, i, &world, normal),
        });
        // The triangle in texel space (row 0 at the top, where V is 1).
        let whole = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
        // A triangle past the square (a trim strip running along its row,
        // decision 0202) paints where the texture repeats: each square
        // it reaches, moved back onto the texture.
        for shift in crate::surface::tile_shifts(&whole, size) {
            let texel = whole.map(|p| p + shift);
            let lo = texel[0].min(texel[1]).min(texel[2]) - Vec2::splat(EDGE_REACH);
            let hi = texel[0].max(texel[1]).max(texel[2]) + Vec2::splat(EDGE_REACH);
            // Only the part the dab can reach.
            let stretched = if stretch > 1.0 {
                (1.0 / normal.dot(toward).abs().max(0.2)).min(stretch)
            } else {
                1.0
            };
            let (lo, hi) = match reach(&world, &texel, dab, stretched * further) {
                Some((a, b)) => (lo.max(a), hi.min(b)),
                None => (lo, hi),
            };
            let lo = lo.max(Vec2::ZERO);
            let hi = hi.min(Vec2::splat(size - 1.0));
            if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
                continue;
            }
            pieces.push(Piece {
                triangle: i as u32,
                full: false,
                world,
                normal,
                texel,
                edges: edge_lines(&texel),
                columns: (lo.x.floor() as u32, hi.x.ceil() as u32),
                rows: (lo.y.floor() as u32, hi.y.ceil() as u32),
                texel_size: texel_size(&world, &texel),
                lay: None,
                fade: fade.unwrap_or(along::Fade::None),
            });
        }
    }
    (pieces, far)
}

/// How a dab's shape is laid on the surface, worked out once a dab
/// (decision 0217): where its middle is, and which way is across and down
/// in it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Frame {
    /// Seen from the camera: offsets on screen.
    Camera,
    /// On the surface where the dab lands: offsets along its flat
    /// (`across` and `down` follow the screen's), wrapped round or fading
    /// off the flat.
    Surface {
        centre: Vec3,
        normal: Vec3,
        across: Vec3,
        down: Vec3,
        wrap: bool,
    },
    /// Along the surface: each piece knows how it lies (decision 0333).
    Along,
    /// On the texture: offsets in texels from the middle's texel,
    /// `radius` texels across.
    Uv { centre: Vec2, radius: f32 },
}

/// The frame for `job`'s dab, from the triangles it reaches, which way the
/// stroke goes in it, in radians, and whether it lies there the other way
/// round (on a UV piece laid out in mirror image).
fn frame_of(job: &DabJob<'_>, pieces: &[Piece]) -> (Frame, f32, bool) {
    let dab = &job.dab;
    // Tips follow the stroke on the surface (decision 0333).
    let follows = job.laying.is_along() && dab.way != Vec3::ZERO;
    let seen = (Frame::Camera, seen_angle(job), false);
    match job.brush.alignment {
        Alignment::Camera => seen,
        Alignment::Wrap | Alignment::Planar => {
            match surface_frame(job, pieces, job.brush.alignment == Alignment::Wrap) {
                // Across is along the stroke.
                Some(frame) if follows => (frame, 0.0, false),
                Some(frame) => (frame, dab.angle, false),
                None => seen,
            }
        }
        Alignment::Uv => {
            // The triangle the middle lies on (the nearest), and how many
            // texels a world unit spans there.
            let mut best: Option<(f32, Vec2, f32, f32, bool)> = None;
            for piece in pieces {
                let Some((weights, gap)) = on_triangle(&piece.world, dab.world) else {
                    continue;
                };
                let outside = weights.iter().map(|w| (-w).max(0.0)).sum::<f32>();
                let score = gap + outside * dab.world_radius.max(1e-3) * 4.0;
                if best.is_some_and(|b| b.0 <= score) {
                    continue;
                }
                let texel = piece.texel;
                let middle = texel[0] * weights[0] + texel[1] * weights[1] + texel[2] * weights[2];
                let way = texel_way(&piece.world, &texel, dab.way);
                let angle = match way.filter(|_| follows) {
                    Some(way) => way.to_angle(),
                    None => dab.angle,
                };
                // Down in the dab, square to the way it goes on the shape.
                let down = dab.way.cross(piece.normal) * if dab.mirrored { -1.0 } else { 1.0 };
                let flipped = way
                    .zip(texel_way(&piece.world, &texel, down))
                    .is_some_and(|(way, down)| way.perp().dot(down) < 0.0);
                let per_unit = texels_per_unit(&piece.world, &texel);
                best = Some((score, middle, per_unit, angle, flipped));
            }
            match best {
                Some((_, centre, per_unit, angle, flipped)) if per_unit > 0.0 => (
                    Frame::Uv {
                        centre,
                        radius: dab.world_radius * per_unit,
                    },
                    angle,
                    flipped,
                ),
                _ => seen,
            }
        }
    }
}

/// Which way a dab seen from the camera lies on screen, in radians: as its
/// way along the shape is seen, for one that keeps it.
fn seen_angle(job: &DabJob<'_>) -> f32 {
    let (dab, view) = (&job.dab, job.target.view);
    if dab.way == Vec3::ZERO || !job.brush.has_form() {
        return dab.angle;
    }
    let at = |p: Vec3| view.screen(p).map(|s| s.0);
    let to = dab.world + dab.way * (dab.world_radius * 0.1).max(1e-4);
    match at(dab.world).zip(at(to)).map(|(a, b)| b - a) {
        Some(by) if by != Vec2::ZERO && by.is_finite() => by.to_angle(),
        _ => dab.angle,
    }
}

/// The surface frame: the surface's facing round the dab's middle (the
/// triangles near it, the larger and nearer counting for more), turned
/// to the camera, with across and down along the screen's.
fn surface_frame(job: &DabJob<'_>, pieces: &[Piece], wrap: bool) -> Option<Frame> {
    let dab = &job.dab;
    let near = (dab.world_radius * 0.5).max(1e-4);
    let mut sum = Vec3::ZERO;
    let mut nearest: Option<(f32, Vec3)> = None;
    if job.laying.is_along() {
        let normal = along::facing(job, pieces)?;
        let (across, down) = along::axes(job, normal)?;
        return Some(Frame::Surface {
            centre: dab.world,
            normal,
            across,
            down,
            wrap,
        });
    }
    for piece in pieces {
        let Some((_, gap)) = on_triangle(&piece.world, dab.world) else {
            continue;
        };
        let area = (piece.world[1] - piece.world[0])
            .cross(piece.world[2] - piece.world[0])
            .length();
        let middle = (piece.world[0] + piece.world[1] + piece.world[2]) / 3.0;
        let closeness = (1.0 - middle.distance(dab.world) / (2.0 * near)).max(0.0);
        sum += piece.normal * area * closeness;
        if nearest.is_none_or(|n| gap < n.0) {
            nearest = Some((gap, piece.normal));
        }
    }
    let mut normal = sum.try_normalize().or(nearest.map(|n| n.1))?;
    let toward = job.target.view.toward_camera(dab.world);
    if normal.dot(toward) < 0.0 {
        normal = -normal;
    }
    let (across, down) = along::axes(job, normal)?;
    Some(Frame::Surface {
        centre: dab.world,
        normal,
        across,
        down,
        wrap,
    })
}

/// Where `point` falls on the plane of triangle `world`: its weights and
/// how far it lies off the plane.
fn on_triangle(world: &[Vec3; 3], point: Vec3) -> Option<([f32; 3], f32)> {
    let (e1, e2) = (world[1] - world[0], world[2] - world[0]);
    let d = point - world[0];
    let (d00, d01, d11) = (e1.dot(e1), e1.dot(e2), e2.dot(e2));
    let (d20, d21) = (d.dot(e1), d.dot(e2));
    let den = d00 * d11 - d01 * d01;
    if den.abs() < 1e-12 {
        return None;
    }
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    let normal = e1.cross(e2).normalize_or_zero();
    Some(([1.0 - v - w, v, w], d.dot(normal).abs()))
}

/// Which way along the surface `way` runs on the texture, on a triangle
/// (not how far); `None` for no way, or a triangle with no area.
fn texel_way(world: &[Vec3; 3], texel: &[Vec2; 3], way: Vec3) -> Option<Vec2> {
    if way == Vec3::ZERO {
        return None;
    }
    texel_move(world, texel, way)?.try_normalize()
}

/// How far a move of `by` along the surface goes on the texture, on a
/// triangle; `None` for one with no area.
pub(crate) fn texel_move(world: &[Vec3; 3], texel: &[Vec2; 3], by: Vec3) -> Option<Vec2> {
    let ([_, v0, w0], _) = on_triangle(world, world[0])?;
    let ([_, v, w], _) = on_triangle(world, world[0] + by)?;
    Some((texel[1] - texel[0]) * (v - v0) + (texel[2] - texel[0]) * (w - w0))
}

/// How many texels a world unit spans on a triangle, on average over its
/// area.
fn texels_per_unit(world: &[Vec3; 3], texel: &[Vec2; 3]) -> f32 {
    let area = (world[1] - world[0]).cross(world[2] - world[0]).length();
    let flat = (texel[1] - texel[0]).perp_dot(texel[2] - texel[0]).abs();
    if area <= 1e-12 {
        return 0.0;
    }
    (flat / area).sqrt()
}

/// A texel's offset from the dab's middle and the dab's radius, in the
/// frame's units, and how much of it stays (a planar dab fading where the
/// surface leaves its flat).
fn offset_in(
    frame: &Frame,
    texel: Vec2,
    (at, facing): (Vec3, Vec3),
    screen: Vec2,
    dab: &Dab,
) -> (Vec2, f32, f32) {
    match *frame {
        Frame::Camera => (screen - dab.screen, dab.radius, 1.0),
        Frame::Surface {
            centre,
            normal,
            across,
            down,
            wrap,
        } => {
            let d = at - centre;
            let flat = Vec2::new(d.dot(across), d.dot(down));
            let r = dab.world_radius;
            if wrap {
                // Measured along the surface (the straight way there, which
                // follows a curve closely within a dab): the dab bends
                // round instead of stretching.
                (flat.normalize_or_zero() * d.length(), r, 1.0)
            } else {
                // Fading where the surface leaves the flat: by how far off
                // it the place is, and by how far the surface there turns
                // from the flat's facing, so a stamp doesn't run down the
                // side of an edge as streaks (a review found it did).
                let off = d.dot(normal).abs();
                let t = ((off - 0.25 * r) / (0.5 * r).max(1e-6)).clamp(0.0, 1.0);
                let by_place = 1.0 - t * t * (3.0 - 2.0 * t);
                let turn = ((facing.dot(normal) - 0.5) / 0.4).clamp(0.0, 1.0);
                let by_facing = turn * turn * (3.0 - 2.0 * turn);
                (flat, r, by_place * by_facing)
            }
        }
        // Measured on each piece itself (`offset_along`).
        Frame::Along => (Vec2::INFINITY, dab.world_radius, 0.0),
        Frame::Uv { centre, radius } => (texel - centre, radius, 1.0),
    }
}

/// The offset along the surface of the place at `weights` on a piece laid
/// out in `ways`: the shortest.
fn offset_along(ways: &[crate::wrap::Laid], weights: [f32; 3]) -> Vec2 {
    if let [only] = ways {
        return only.offset(only.at(weights));
    }
    let mut best = (f32::INFINITY, Vec2::INFINITY);
    for laid in ways {
        let at = laid.at(weights);
        let distance = laid.distance(at);
        if distance < best.0 {
            best = (distance, at.normalize_or_zero() * distance);
        }
    }
    best.1
}

/// [`paint_dabs`] on at most `cores` threads.
fn paint_dabs_on(canvas: &mut StrokeCanvas, jobs: &[DabJob<'_>], cores: usize) {
    ReadyDabs::on(jobs, canvas.image().size(), (cores, &[&*canvas])).paint(canvas, None);
}

/// A texel of a piece a dab reaches.
struct Reached {
    x: u32,
    y: u32,
    /// How far it lies from the dab's middle, in its frame, and the dab's
    /// radius there.
    offset: Vec2,
    radius: f32,
    /// How wide it is, in the same units.
    size: f32,
    /// How much of the dab it can take: less where the surface turns away.
    share: f32,
    /// Its place in the world, and on screen.
    at: Vec3,
    screen: Vec2,
}

/// Goes over the texels of `piece` in the rows `rows` that `ready`'s dab
/// reaches and the camera sees, every `stride`th both ways, leaving out
/// those `skip` says so of; both get `on` to work with. The weights, world place and screen place of
/// each are worked out along the rows from sums made once per piece (they
/// change evenly across a triangle), and each row only goes over the
/// texels inside the triangle (decision 0188).
fn visit<C>(
    on: &mut C,
    (rows, stride): (std::ops::Range<u32>, u32),
    (piece, sure): (&Piece, sure::Sure),
    ready: &Ready<'_>,
    skip: impl Fn(&C, u32, u32) -> bool,
    mut each: impl FnMut(&mut C, &Reached),
) {
    let (target, dab, frame) = (&ready.job.target, &ready.job.dab, &ready.frame);
    let first = piece.rows.0.max(rows.start);
    let last = piece.rows.1.min(rows.end.saturating_sub(1));
    if rows.is_empty() || first > last {
        return;
    }
    let world = &piece.world;
    // The weights as sums of x and y: v = vx·x + vy·y + vc, and so w.
    let [a, b, c] = piece.texel;
    let (v0, v1) = (b - a, c - a);
    let den = v0.x * v1.y - v1.x * v0.y;
    if den.abs() < 1e-14 {
        return;
    }
    let weights_v = glam::Vec3::new(v1.y, -v1.x, v1.x * a.y - a.x * v1.y) / den;
    let weights_w = glam::Vec3::new(-v0.y, v0.x, a.x * v0.y - v0.x * a.y) / den;
    // Each corner in clip space: a texel's is the same weighted sum.
    let clip = sure::in_view(piece, ready);
    let size = target.view.size;
    let through = ready.job.brush.paints_through();
    let fine = ready.job.laying.is_fine();
    let ways = piece.lay.map_or(&[][..], |lay| {
        let (from, count) = (lay.ways.0 as usize, lay.ways.1 as usize);
        ready.ways.get(from..from + count).unwrap_or_default()
    });
    let texel_size = scale_on(piece, ready).0;
    // With a stride, the middle texel of each block.
    let taken = |v: u32| stride <= 1 || v % stride == stride / 2;
    for y in first..=last {
        let py = y as f32 + 0.5;
        if !taken(y) {
            continue;
        }
        for x in sure::run_of(&piece.edges, y, piece.columns) {
            let p = Vec2::new(x as f32 + 0.5, py);
            if !taken(x) || skip(on, x, y) {
                continue;
            }
            let at3 = glam::Vec3::new(p.x, p.y, 1.0);
            let (v, w) = (weights_v.dot(at3), weights_w.dot(at3));
            let mut weights = [1.0 - v - w, v, w];
            if weights.iter().any(|k| *k < 0.0) {
                // Just outside the triangle: its flat goes on there, or a
                // thin line would thicken wherever it crosses an edge. Not
                // on one drawn out so far that this leads off the shape.
                let held = clamp_weights(weights);
                let off = |k: usize| world[k] * (weights[k] - held[k]);
                let by = (off(0) + off(1) + off(2)).length();
                if !fine || by.is_nan() || by > piece.texel_size * 1.5 {
                    weights = held;
                }
            }
            // Laid along the surface, how far a texel is is quickest to
            // tell, and most of those tried are too far.
            let mut along = None;
            if sure.full {
                along = Some(Vec2::ZERO);
            } else if piece.lay.is_some() {
                let offset = offset_along(ways, weights);
                if offset.length_squared() >= ready.reach * ready.reach {
                    continue;
                }
                along = Some(offset);
            }
            let at = world[0] * weights[0] + world[1] * weights[1] + world[2] * weights[2];
            // How squarely the surface faces the camera (1 when painting
            // through): first, as it is the quickest way out.
            let shaded = |n: [Vec3; 3]| {
                let n = n[0] * weights[0] + n[1] * weights[1] + n[2] * weights[2];
                let toward = target.view.toward_camera(at);
                // A facet turned away can't be seen, however it is shaded.
                if piece.normal.dot(toward) <= 0.0 {
                    return 0.0;
                }
                n.normalize_or_zero().dot(toward)
            };
            let seen = match piece.fade {
                along::Fade::None => 1.0,
                along::Fade::AtTheOutline(n) => along::share_seen(shaded(n)),
                // Surfaces seen edge-on take less.
                along::Fade::Turned(n) => (shaded(n) / 0.2).min(1.0),
                along::Fade::Facets => {
                    (piece.normal.dot(target.view.toward_camera(at)) / 0.2).min(1.0)
                }
            };
            if seen <= 0.0 {
                continue;
            }
            let point = clip[0] * weights[0] + clip[1] * weights[1] + clip[2] * weights[2];
            if point.w <= 1e-6 {
                continue;
            }
            let ndc = point.truncate() / point.w;
            let screen = Vec2::new((ndc.x + 1.0) * 0.5 * size.x, (1.0 - ndc.y) * 0.5 * size.y);
            let (offset, radius, kept) = match along {
                Some(offset) => (offset, dab.world_radius, 1.0),
                None => offset_in(frame, p, (at, piece.normal), screen, dab),
            };
            // Out of the dab's reach, before the camera is asked.
            let reach = radius * ready.reach / dab.world_radius.max(1e-9);
            if kept <= 0.0 || offset.length_squared() >= reach * reach {
                continue;
            }
            if !through
                && !sure.seen
                && let Some(map) = target.depth
                && !map.visible(screen, target.view.distance(at))
            {
                continue;
            }
            let reached = Reached {
                x,
                y,
                offset,
                radius,
                size: texel_size,
                share: kept * seen,
                at,
                screen,
            };
            each(on, &reached);
        }
    }
}

/// How wide a texel of `piece` is, and the radius of `ready`'s dab, in the
/// units of the dab's frame.
fn scale_on(piece: &Piece, ready: &Ready<'_>) -> (f32, f32) {
    let dab = &ready.job.dab;
    match ready.frame {
        Frame::Camera => (
            piece.texel_size * dab.radius / dab.world_radius.max(1e-9),
            dab.radius,
        ),
        Frame::Uv { radius, .. } => (1.0, radius),
        _ => (piece.texel_size, dab.world_radius),
    }
}

/// Paints the part of `piece` within `band`.
fn paint_piece(
    band: &mut Band<'_>,
    piece: &Piece,
    ready: &Ready<'_>,
    (brush, color): (&Brush, [f32; 4]),
) {
    let (size, radius) = scale_on(piece, ready);
    let stamp = Stamp::new(brush, ready.tip(radius), ready.turn, band.tip, size);
    let laid = (&stamp, brush, color);
    if band.is_one_by_one() {
        return paint_part(band, &sure::Part::whole(piece), ready, laid);
    }
    let rows = band.rows.clone();
    sure::each_part(piece, &rows, |part| paint_part(band, part, ready, laid));
}

/// [`paint_piece`] for a part of one.
fn paint_part(
    band: &mut Band<'_>,
    part: &sure::Part<'_>,
    ready: &Ready<'_>,
    (stamp, brush, color): (&Stamp<'_>, &Brush, [f32; 4]),
) {
    let (piece, dab) = (part.piece, &ready.job.dab);
    // The most this dab can cover a texel: where the stroke has covered
    // it that much already, there's nothing to work out (but its colour, if
    // it has one of its own).
    let most = dab.strength.clamp(0.0, 1.0);
    let fine = ready.job.laying.is_fine();
    let tinted = !band.tints.is_empty();
    let rows = (band.rows.clone(), 1);
    let quick = !band.is_one_by_one();
    if quick && !tinted && band.is_done(piece, most) {
        return;
    }
    let skip = |band: &Band<'_>, x: u32, y: u32| !tinted && band.covered(x, y) >= most;
    let points = ready.points();
    let grains = fine && brush.tip.has_grain();
    if quick && fine && part.is_blank(ready, stamp) {
        return;
    }
    let sure = match quick {
        true => part.sure(ready, ready.full),
        false => sure::Sure::default(),
    };
    if sure.full
        && sure.seen
        && band.can_fill(brush)
        && let Some(lets) = band.lets_alike(part, ready)
    {
        return band.fill(piece, most * lets, (brush, color));
    }
    // How much of the grain's width a texel is.
    let of_grain = if grains {
        piece.texel_size * ready.shrunk / brush.grain.max(1e-9)
    } else {
        0.0
    };
    visit(band, rows, (piece, sure), ready, skip, |band, t| {
        let place = (t.x, t.y);
        let weight = if sure.full {
            1.0
        } else if fine {
            let texel = TipTexel {
                offset: t.offset,
                size: t.size,
                round: 0.0,
                of_grain,
            };
            let grain = || crate::grain::at(ready.inverse.transform_point3(t.at), brush.grain);
            stamp.lays(&texel, grain)
        } else {
            let round = brush.falloff(t.offset.length(), t.radius);
            (brush.tip).weight(t.offset, t.radius, ready.angle, dab.seed, place, round)
        };
        let weight = weight * t.share;
        if weight > 0.0 {
            let screen = (t.screen, piece.texel_size * points);
            band.cover_at(t.x, t.y, weight * most, (brush, color), Some(screen));
        }
    });
}

/// How wide a texel is on a triangle at `world`, whose corners lie at
/// `texel` on the texture: on average across and down.
pub(crate) fn texel_size(world: &[Vec3; 3], texel: &[Vec2; 3]) -> f32 {
    let (e1, e2) = (world[1] - world[0], world[2] - world[0]);
    let (v0, v1) = (texel[1] - texel[0], texel[2] - texel[0]);
    let den = v0.perp_dot(v1);
    if den.abs() < 1e-14 {
        return 0.0;
    }
    let across = (e1 * v1.y - e2 * v0.y) / den;
    let down = (e2 * v0.x - e1 * v1.x) / den;
    let size = (across.length() + down.length()) * 0.5;
    if size.is_finite() { size } else { 0.0 }
}

/// How far from its middle `job`'s dab reaches, in the world, on texels
/// `texel` across: a brush whose edge is smoothed over a texel reaches half
/// a texel further, and one that softens looks at what lies round it.
fn reach_of(job: &DabJob<'_>, texel: f32) -> f32 {
    let radius = job.dab.world_radius;
    if !job.laying.is_fine() || radius <= 0.0 {
        return radius;
    }
    let looks = effects::looks_to(&job.brush, radius / texel.max(1e-9));
    radius * looks.min(4.0) + texel * 0.5
}

/// The columns of row `py` (a texel middle's height) that can be within
/// a triangle of `edges`, inside `columns`: a little wide, so the texels
/// at its ends are still tested one by one.
fn row_span(edges: &[(Vec2, Vec2); 3], py: f32, columns: (u32, u32)) -> Option<(u32, u32)> {
    let (mut lo, mut hi) = (columns.0 as f32, columns.1 as f32);
    for (on, inside) in edges {
        // Within: inside.x · (x + 0.5) + rest ≥ −EDGE_REACH.
        let rest = inside.x * 0.5 + inside.y * py - on.dot(*inside);
        let bound = (-EDGE_REACH - rest) / inside.x;
        if inside.x > 1e-6 {
            lo = lo.max(bound.floor() - 1.0);
        } else if inside.x < -1e-6 {
            hi = hi.min(bound.ceil() + 1.0);
        } else if rest < -EDGE_REACH - 1e-3 {
            return None;
        }
    }
    if lo.is_nan() || hi.is_nan() || lo > hi {
        return None;
    }
    Some((
        lo.max(columns.0 as f32) as u32,
        hi.min(columns.1 as f32) as u32,
    ))
}

/// The texel box the dab can reach on a triangle, from its middle's place
/// on the triangle and how many texels a world unit spans there,
/// `stretched` times as far (a camera dab on a turned surface).
fn reach(world: &[Vec3; 3], texel: &[Vec2; 3], dab: &Dab, stretched: f32) -> Option<(Vec2, Vec2)> {
    let mut texels_per_unit = 0.0f32;
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let length = world[a].distance(world[b]);
        if length > 1e-6 {
            texels_per_unit = texels_per_unit.max(texel[a].distance(texel[b]) / length);
        }
    }
    if texels_per_unit <= 0.0 {
        return None;
    }
    // The dab's middle placed on the triangle's plane, in its weights.
    let (e1, e2) = (world[1] - world[0], world[2] - world[0]);
    let d = dab.world - world[0];
    let (d00, d01, d11) = (e1.dot(e1), e1.dot(e2), e2.dot(e2));
    let (d20, d21) = (d.dot(e1), d.dot(e2));
    let den = d00 * d11 - d01 * d01;
    if den.abs() < 1e-12 {
        return None;
    }
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    let middle = texel[0] * (1.0 - v - w) + texel[1] * v + texel[2] * w;
    let r = dab.world_radius * stretched * texels_per_unit * 1.2 + 2.0;
    Some((middle - Vec2::splat(r), middle + Vec2::splat(r)))
}

/// A triangle's three edges as lines: a point on each, and the unit
/// normal pointing inside.
fn edge_lines(t: &[Vec2; 3]) -> [(Vec2, Vec2); 3] {
    let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    [(0, 1), (1, 2), (2, 0)].map(|(a, b)| {
        let e = t[b] - t[a];
        let inside = Vec2::new(-e.y, e.x).normalize_or_zero() * sign;
        (t[a], inside)
    })
}

/// Whether `p` is inside the triangle or within [`EDGE_REACH`] texels of
/// it.
fn within(edges: &[(Vec2, Vec2); 3], p: Vec2) -> bool {
    edges
        .iter()
        .all(|(on, inside)| (p - *on).dot(*inside) >= -EDGE_REACH)
}

/// Weights moved inside the triangle (for texels just outside its edge).
fn clamp_weights(w: [f32; 3]) -> [f32; 3] {
    let w = w.map(|v| v.max(0.0));
    let sum = w[0] + w[1] + w[2];
    if sum <= 0.0 {
        return [1.0 / 3.0; 3];
    }
    w.map(|v| v / sum)
}

/// Where the dabs of a stroke go as the mouse moves from `from` to `to`,
/// every `step` points. `since` is how far the mouse has gone since the
/// last dab (`None` at a stroke's start: a dab at once at `from`).
pub fn dabs_along(from: Vec2, to: Vec2, step: f32, since: &mut Option<f32>) -> Vec<Vec2> {
    dabs_apart((from, to), step, since, &mut crate::Gaps::default())
}

/// [`dabs_along`] with the gaps between them as `gaps` has them.
pub fn dabs_apart(
    (from, to): (Vec2, Vec2),
    step: f32,
    since: &mut Option<f32>,
    gaps: &mut crate::Gaps,
) -> Vec<Vec2> {
    let step = step.max(0.5);
    let mut out = Vec::new();
    let gone = match since {
        Some(gone) => *gone,
        None => {
            out.push(from);
            0.0
        }
    };
    let length = from.distance(to);
    let mut at = step * gaps.next() - gone;
    while at <= length {
        out.push(from.lerp(to, at / length.max(1e-6)));
        gaps.on();
        at += step * gaps.next();
    }
    *since = Some(length - (at - step * gaps.next()));
    out
}

#[cfg(test)]
mod dense_tests;
#[cfg(test)]
mod even_tests;
#[cfg(test)]
mod fine_tests;
#[cfg(test)]
mod lock_tests;
#[cfg(test)]
mod stencil_tests;
#[cfg(test)]
mod sure_tests;
#[cfg(test)]
pub(crate) mod tests;
