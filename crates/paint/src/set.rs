//! Texture sets and their layers ([decision 0177](../../../docs/decisions/0177-texture-painter-plan.md)).
//!
//! A **texture set** is the textures one material is painted with. It
//! belongs to a material by name: materials with the same name are one
//! material in an export, across objects, so they share one texture set.
//! Its **layers** are mixed bottom first into what the surface shows.

use crate::image::Image;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The most layers a texture set may have.
pub const MAX_LAYERS: usize = 256;

/// The most characters in a layer's name.
pub const MAX_NAME: usize = 200;

/// The deepest groups may nest.
pub const MAX_DEPTH: usize = 8;

pub use crate::blend::Blend;

/// What a layer holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    /// Painted pixels.
    Paint(Image),
    /// One colour over the whole texture (a fill layer), sRGB with alpha:
    /// shaped by clipping it to the layer below (and by masks, later).
    Fill([u8; 4]),
    /// A group: its layers, bottom first, mixed together and then laid on
    /// as one layer.
    Group(Vec<Layer>),
    /// No paint of its own: it changes the colours of what lies under it
    /// ([decision 0348](../../../docs/decisions/0348-colour-change-layers.md)).
    Change(crate::SharedChange),
}

/// One dab of a stroke as painted, kept to paint it again later (at
/// another texture size, or after the shape changed): in the shape's own
/// space.
///
/// A dab painted flat in the UV Editor (decision 0180) has no way towards
/// a camera: its `toward` is zero, `at` holds its place on the texture
/// (U, V, 0) and `radius` is in texture widths. See [`DabRecord::flat`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DabRecord {
    /// Its middle on the surface.
    pub at: glam::Vec3,
    /// The way towards the camera there (unit length), or zero for a dab
    /// painted flat on the texture.
    pub toward: glam::Vec3,
    /// Its radius on the surface (in texture widths for a flat dab).
    pub radius: f32,
    /// How strongly it covered, 0 to 1 (the pen's pressure on the flow,
    /// decision 0184; 1 with a mouse).
    pub strength: f32,
    /// Which way the stroke went there, along the surface (unit length;
    /// for a flat dab across and down the texture), for tips that follow
    /// it. Zero when it isn't known: a dab before any movement, and in
    /// strokes from before decision 0333.
    pub way: glam::Vec3,
    /// Whether it is mirror painting's other side, its tip turned the
    /// mirrored way.
    pub mirrored: bool,
    /// How the pen leant, along the stroke and across it (0 upright, 1
    /// flat), for tips of bristles (decision 0337).
    pub lean: glam::Vec2,
    /// How it grew from the stroke, for a brush whose dabs do (decision
    /// 0351).
    pub sprout: crate::Sprout,
}

impl DabRecord {
    /// A dab painted flat on the texture at `uv`, `radius` texture widths
    /// across.
    pub fn flat(uv: glam::Vec2, radius: f32, strength: f32) -> Self {
        Self {
            at: uv.extend(0.0),
            toward: glam::Vec3::ZERO,
            radius,
            strength,
            way: glam::Vec3::ZERO,
            mirrored: false,
            lean: glam::Vec2::ZERO,
            sprout: crate::Sprout::None,
        }
    }

    /// The same flat dab with its tip turned to `angle`, in radians (as
    /// [`crate::flat::FlatDab`] has it).
    pub fn turned(self, angle: f32) -> Self {
        Self {
            way: glam::Vec2::from_angle(angle).extend(0.0),
            ..self
        }
    }

    /// Where it was on the texture, if it was painted flat there.
    pub fn flat_uv(&self) -> Option<glam::Vec2> {
        (self.toward == glam::Vec3::ZERO).then(|| self.at.truncate())
    }
}

/// A click or drag of the polygon fill tool, kept with its stroke
/// (decision 0182): the polygon clicked, by its id (stable through
/// modelling), and how much it filled from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillRecord {
    /// The polygon clicked.
    pub face: u32,
    /// The polygon alone, its UV piece, or its whole material.
    pub by: crate::fill::FillBy,
}

/// A clean shape laid in a stroke, kept to be laid again as clean at any
/// size ([decision 0350](../../../docs/decisions/0350-clean-lines-and-shapes.md)).
#[derive(Debug, Clone, PartialEq)]
pub struct FigureRecord {
    /// The shape, as it lies on its flat.
    pub figure: crate::Figure,
    /// The view it was laid through, in the shape's own space, its flat
    /// being that view in screen points; `None` for one flat on the texture,
    /// in texture widths, down from the top.
    pub view: Option<crate::View>,
}

impl FigureRecord {
    /// Whether its numbers are real and in range.
    pub fn is_valid(&self) -> bool {
        let sees = |v: &crate::View| {
            v.view_projection.is_finite()
                && v.size.is_finite()
                && v.size.min_element() > 0.0
                && v.size.max_element() <= 65_536.0
                && v.eye.is_finite()
                && v.forward.is_normalized()
        };
        self.figure.is_valid() && self.view.as_ref().is_none_or(sees)
    }
}

/// One stroke as painted (decision 0179): the brush and its dabs.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeRecord {
    /// Paint or erase.
    pub kind: crate::BrushKind,
    /// Its colour (sRGB, with alpha).
    pub color: [u8; 4],
    /// Its hardness, 0 to 1.
    pub hardness: f32,
    /// Its flow, 0 to 1.
    pub flow: f32,
    /// Whether it painted hidden parts too.
    pub through: bool,
    /// Its dabs, in order.
    pub dabs: Vec<DabRecord>,
    /// What the polygon fill tool filled, in order (decision 0182).
    pub fills: Vec<FillRecord>,
    /// The clean shapes laid, in order, before any dabs.
    pub figures: Vec<FigureRecord>,
    /// The brush's tip (decision 0185).
    pub tip: crate::tip::Tip,
    /// How its dabs were laid on the surface (decision 0217).
    pub alignment: crate::brush::Alignment,
    /// Which way of working that out it was painted with (decision 0333).
    pub laying: crate::brush::Laying,
    /// How wide the grain was that its tip caught on, in the shape's own
    /// units ([`crate::grain::width`], decision 0337); 0 for a tip that
    /// has none, and for strokes from before.
    pub grain: f32,
    /// The stroke's own number ([`crate::Brush::seed`], decision 0337).
    pub seed: u32,
    /// Whether its layer's see-through part was locked
    /// ([`Layer::locked`]).
    pub locked: bool,
    /// How flat its tip was, which way it lay and how its dabs varied
    /// (decision 0349). Its dabs are kept as they were before varying.
    pub form: crate::Form,
    /// The picture its tip was ([`crate::Tip::Picture`]), shared by the
    /// strokes painted with it.
    pub picture: Option<Arc<sculpt::Alpha>>,
    /// Whether it was painted on a texture that tiles
    /// ([`TextureSet::repeats`]): over all of it, its dabs, its shapes and
    /// its fills alike, whatever lies there.
    pub repeats: bool,
}

// Its numbers are real ones ([`StrokeRecord::is_valid`]), so it equals
// itself. Saying so lets shared strokes be told the same without comparing
// their dabs: a long project has a million, compared several times a frame
// (the painter's review, R11).
impl Eq for StrokeRecord {}

impl StrokeRecord {
    /// The brush it was painted with, but for its size, its spacing and its
    /// tip's picture.
    pub fn brush(&self) -> crate::Brush {
        crate::Brush {
            kind: self.kind,
            color: self.color,
            hardness: self.hardness,
            flow: self.flow,
            through: self.through,
            tip: self.tip,
            alignment: self.alignment,
            grain: self.grain,
            seed: self.seed,
            form: self.form,
            ..crate::Brush::default()
        }
    }

    /// The number of each of its dabs, for the tips that scatter: mirror
    /// painting's other dab has its own dab's, so the two sides match.
    pub fn seeds(&self) -> impl Iterator<Item = u32> + '_ {
        let mut next = 0u32;
        self.dabs.iter().map(move |dab| {
            if !dab.mirrored {
                next += 1;
            }
            next.saturating_sub(1)
        })
    }

    /// How far it will have gone at its next dab, at `at` and of `radius`,
    /// having gone `gone` at its last ([`Self::gone`] says the same).
    pub fn gone_on(&self, gone: f32, at: glam::Vec3, radius: f32) -> f32 {
        let last = self.dabs.iter().rev().find(|d| !d.mirrored);
        crate::tip::gone_on(gone, last.map(|d| (d.at, d.radius)), at, radius)
    }

    /// How far it had gone at each of its dabs, in the brush's radii
    /// ([`crate::tip::gone_on`]); at mirror painting's other dab as far as at
    /// its own.
    pub fn gone(&self) -> impl Iterator<Item = f32> + '_ {
        let (mut gone, mut last) = (0.0, None);
        self.dabs.iter().map(move |dab| {
            if !dab.mirrored {
                gone = crate::tip::gone_on(gone, last, dab.at, dab.radius);
                last = Some((dab.at, dab.radius));
            }
            gone
        })
    }

    /// Whether its numbers are real and in range.
    pub fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.hardness)
            && (0.0..=1.0).contains(&self.flow)
            && self.grain.is_finite()
            && self.grain >= 0.0
            && self.form.is_valid()
            && self.figures.iter().all(FigureRecord::is_valid)
            && self.dabs.iter().all(|d| {
                d.at.is_finite()
                    && d.toward.is_finite()
                    && d.radius.is_finite()
                    && d.radius >= 0.0
                    && (0.0..=1.0).contains(&d.strength)
                    && d.way.is_finite()
                    && d.lean.is_finite()
                    && d.lean.length() <= 1.001
            })
    }
}

/// One layer of a texture set.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// Its name, as the Paint layers panel shows it.
    pub name: String,
    /// Whether it is mixed in (a hidden layer keeps its pixels).
    pub visible: bool,
    /// How much of it shows, 0 to 1.
    pub opacity: f32,
    /// How it mixes onto the layers under it.
    pub blend: Blend,
    /// Whether it shows only where the layer below it (the nearest
    /// unclipped one) is painted: clipped to the layer below.
    pub clipped: bool,
    /// Whether its see-through part is locked ([decision 0342](../../../docs/decisions/0342-a-lock-on-the-see-through-part.md)):
    /// strokes change the colours of what is painted on it, never how
    /// much is there.
    pub locked: bool,
    /// For a group, whether the Paint layers panel shows its layers.
    pub expanded: bool,
    /// What it holds.
    pub content: Content,
    /// Where it shows, if it has a mask (decision 0182).
    pub mask: Option<Mask>,
    /// The strokes painted on it, oldest first (decision 0179), kept to
    /// paint them again later. Shared, so copying a layer is cheap.
    pub strokes: Vec<std::sync::Arc<StrokeRecord>>,
    /// For a gradient fill (decision 0194), its settings: its pixels are
    /// made from them on the shape, and it isn't painted into.
    pub gradient: Option<crate::Gradient>,
    /// For a light-and-shade layer (decision 0196), its settings: like a
    /// gradient, made from them on the shape and not painted into.
    pub lighting: Option<crate::Lighting>,
    /// For a material layer (decision 0210), its settings: like a
    /// gradient, made from them on the shape and not painted into.
    pub material: Option<crate::MaterialFill>,
    /// For a graph fill (Phase 12, milestone 5, decision 0261), which
    /// material graph and its own values: like a material layer, made on
    /// the shape and not painted into.
    pub graph: Option<crate::GraphFill>,
    /// For a Seam blend layer (decision 0293), which seams it blends and
    /// how wide: made from the layers under it, not painted into.
    pub seam_blend: Option<crate::SeamBlend>,
    /// For a decal ([decision 0353](../../../docs/decisions/0353-stencils-and-decals.md)),
    /// its picture and where it lies: made on the shape, not painted into.
    pub decal: Option<crate::Decal>,
    /// The realism channels it changes (decision 0207): roughness, metal
    /// and glow, painted or one value each.
    pub channels: crate::channel::Channels,
    /// Whether it is there only for the layers clipped to it to show
    /// through, adding nothing itself: how
    /// [`crate::channel::channel_view`] keeps a clipped layer clipped in a
    /// channel the layer under it doesn't change. Never on in a project's
    /// own layers, and not saved.
    pub stencil: bool,
}

/// Whether `strokes` are valid, those that were there `before` taken for it.
fn strokes_valid(strokes: &[Arc<StrokeRecord>], before: Option<&[Arc<StrokeRecord>]>) -> bool {
    strokes.iter().enumerate().all(|(i, stroke)| {
        let there = before.and_then(|b| b.get(i));
        there.is_some_and(|b| Arc::ptr_eq(b, stroke)) || stroke.is_valid()
    })
}

impl Layer {
    /// A visible paint layer called `name` holding `image`, fully opaque.
    pub fn paint(name: impl Into<String>, image: Image) -> Self {
        Self::holding(name, Content::Paint(image))
    }

    /// A visible fill layer called `name` of colour `color`.
    pub fn fill(name: impl Into<String>, color: [u8; 4]) -> Self {
        Self::holding(name, Content::Fill(color))
    }

    /// A visible, open group called `name` holding `layers` (bottom
    /// first).
    pub fn group(name: impl Into<String>, layers: Vec<Layer>) -> Self {
        Self::holding(name, Content::Group(layers))
    }

    /// A visible Colour change layer called `name`, doing `settings`.
    pub fn change(name: impl Into<String>, settings: crate::ColourChange) -> Self {
        Self::holding(name, Content::Change(crate::SharedChange::new(settings)))
    }

    fn holding(name: impl Into<String>, content: Content) -> Self {
        Self {
            name: name.into(),
            visible: true,
            opacity: 1.0,
            blend: Blend::Normal,
            clipped: false,
            locked: false,
            expanded: true,
            content,
            mask: None,
            strokes: Vec::new(),
            gradient: None,
            lighting: None,
            material: None,
            graph: None,
            seam_blend: None,
            decal: None,
            channels: crate::channel::Channels::default(),
            stencil: false,
        }
    }

    /// Whether its pixels are made from settings on the shape (a gradient,
    /// light and shade, a material, a graph, a seam blend or a decal), so strokes
    /// don't go into it.
    pub fn is_made(&self) -> bool {
        self.gradient.is_some()
            || self.lighting.is_some()
            || self.material.is_some()
            || self.graph.is_some()
            || self.seam_blend.is_some()
            || self.decal.is_some()
    }

    /// Its painted pixels, for a paint layer.
    pub fn image(&self) -> Option<&Image> {
        match &self.content {
            Content::Paint(image) => Some(image),
            _ => None,
        }
    }

    /// Its painted pixels to change, for a paint layer.
    pub fn image_mut(&mut self) -> Option<&mut Image> {
        match &mut self.content {
            Content::Paint(image) => Some(image),
            _ => None,
        }
    }

    /// Its settings, for a Colour change layer.
    pub fn colour_change(&self) -> Option<&crate::ColourChange> {
        match &self.content {
            Content::Change(change) => Some(change.settings()),
            _ => None,
        }
    }

    /// Its layers, for a group (bottom first).
    pub fn children(&self) -> Option<&Vec<Layer>> {
        match &self.content {
            Content::Group(layers) => Some(layers),
            _ => None,
        }
    }

    /// Its layers to change, for a group.
    pub fn children_mut(&mut self) -> Option<&mut Vec<Layer>> {
        match &mut self.content {
            Content::Group(layers) => Some(layers),
            _ => None,
        }
    }

    /// How many layers it is: one, and a group's layers too.
    pub fn count(&self) -> usize {
        1 + self
            .children()
            .map_or(0, |c| c.iter().map(Layer::count).sum())
    }

    /// How many levels of groups it holds (0 for a layer that isn't a
    /// group).
    pub fn depth(&self) -> usize {
        self.children()
            .map_or(0, |c| 1 + c.iter().map(Layer::depth).max().unwrap_or(0))
    }

    /// Whether its numbers are real and in range and its name is
    /// reasonable (its layers too, for a group).
    pub fn is_valid(&self) -> bool {
        self.is_valid_after(None)
    }

    /// [`Self::is_valid`] for a layer that was `before`, which was.
    fn is_valid_after(&self, before: Option<&Layer>) -> bool {
        self.opacity.is_finite()
            && (0.0..=1.0).contains(&self.opacity)
            && self.name.chars().count() <= MAX_NAME
            && strokes_valid(&self.strokes, before.map(|b| &b.strokes[..]))
            && self.gradient.as_ref().is_none_or(crate::Gradient::is_valid)
            && self.lighting.as_ref().is_none_or(crate::Lighting::is_valid)
            && self
                .material
                .as_ref()
                .is_none_or(crate::MaterialFill::is_valid)
            && self.graph.as_ref().is_none_or(crate::GraphFill::is_valid)
            && self
                .seam_blend
                .as_ref()
                .is_none_or(crate::SeamBlend::is_valid)
            && self.decal.as_ref().is_none_or(crate::Decal::is_valid)
            && [
                self.gradient.is_some(),
                self.lighting.is_some(),
                self.material.is_some(),
                self.graph.is_some(),
                self.seam_blend.is_some(),
                self.decal.is_some(),
            ]
            .iter()
            .filter(|m| **m)
            .count()
                <= 1
            && self.children().is_none_or(|c| {
                let before = before.and_then(Layer::children);
                c.iter()
                    .enumerate()
                    .all(|(i, l)| l.is_valid_after(before.and_then(|b| b.get(i))))
            })
            && self
                .colour_change()
                .is_none_or(crate::ColourChange::is_valid)
            && channels_fit(self)
            && self.mask.as_ref().is_none_or(|m| {
                let before = before.and_then(|b| b.mask.as_ref());
                strokes_valid(&m.strokes, before.map(|b| &b.strokes[..]))
                    && m.smart.as_ref().is_none_or(crate::SmartMask::is_valid)
            })
    }

    /// Roughly how many bytes it takes.
    pub fn memory_size(&self) -> usize {
        size_of::<Self>()
            + self.name.len()
            + self
                .strokes
                .iter()
                .map(|s| size_of::<StrokeRecord>() + s.dabs.len() * size_of::<DabRecord>())
                .sum::<usize>()
            + match &self.content {
                Content::Paint(image) => image.memory_size(),
                Content::Fill(_) => 0,
                Content::Change(change) => size_of_val(change.settings()),
                Content::Group(layers) => layers.iter().map(Layer::memory_size).sum(),
            }
            + self.mask.as_ref().map_or(0, |m| {
                let touch = m.touch.as_ref();
                m.image.memory_size()
                    + touch.map_or(0, |t| t.made.memory_size() + t.painted.memory_size())
            })
            + self.channels.memory_size()
            + self
                .seam_blend
                .as_ref()
                .map_or(0, |b| b.seams.len() * size_of::<crate::SeamId>())
            + (self.decal.as_ref()).map_or(0, |d| d.picture.memory_size())
    }
}

/// Whether `layer`'s channel parts fit what it holds: painted parts on a
/// paint layer, values on a fill, none on a group or a Colour change
/// (decision 0207).
fn channels_fit(layer: &Layer) -> bool {
    use crate::channel::{Channel, ChannelPart};
    Channel::ALL
        .iter()
        .all(|c| match (&layer.content, layer.channels.get(*c)) {
            (_, None) => true,
            (Content::Paint(image), Some(ChannelPart::Paint(part))) => part.size() == image.size(),
            (Content::Fill(_), Some(ChannelPart::Fill(_))) => true,
            _ => false,
        })
}

/// Where a layer shows (decision 0182): painted in grey over a white or
/// black base. White shows the layer, black hides it, grey shows it
/// partly; the paint's lightness counts, as in Substance Painter.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    /// What is painted on the mask.
    pub image: Image,
    /// Whether the unpainted mask shows the layer (white) or hides it
    /// (black).
    pub white: bool,
    /// Whether it works the other way round: white hides, black shows.
    pub inverted: bool,
    /// The strokes painted on it, oldest first.
    pub strokes: Vec<std::sync::Arc<StrokeRecord>>,
    /// For a smart mask (decision 0195), its settings: its pixels are
    /// made from them on the shape.
    pub smart: Option<crate::SmartMask>,
    /// What was painted on a smart mask, and the mask as made under it
    /// ([decision 0356](../../../docs/decisions/0356-touching-up-smart-masks.md));
    /// `image` is then the two together. `strokes` are the touch-ups'.
    pub touch: Option<crate::Touch>,
}

impl Mask {
    /// A mask `size` pixels across, showing everything (`white`) or
    /// nothing; `None` for a size out of range.
    pub fn new(size: u32, white: bool) -> Option<Self> {
        Some(Self {
            image: Image::new(size)?,
            white,
            inverted: false,
            strokes: Vec::new(),
            smart: None,
            touch: None,
        })
    }

    /// How much of the layer shows (0 to 1) where the mask's pixel is
    /// `pixel`.
    pub fn amount(&self, pixel: [u8; 4]) -> f32 {
        amount(pixel, self.white, self.inverted)
    }
}

/// How much a mask with base `white`, painted with `pixel`, shows (0 to
/// 1), the other way round when `inverted`.
pub fn amount(pixel: [u8; 4], white: bool, inverted: bool) -> f32 {
    let base = if white { 1.0 } else { 0.0 };
    let lightness =
        (0.3 * pixel[0] as f32 + 0.59 * pixel[1] as f32 + 0.11 * pixel[2] as f32) / 255.0;
    let a = pixel[3] as f32 / 255.0;
    let value = base * (1.0 - a) + lightness * a;
    if inverted { 1.0 - value } else { value }
}

/// The textures one material is painted with.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureSet {
    /// Pixels across its textures.
    pub size: u32,
    /// Its layers, bottom first.
    pub layers: Vec<Layer>,
    /// Whether it uses the realism channels (decision 0207): the brush
    /// and fill layers offer roughness, metal and glow. Hand-painted sets
    /// keep to colour, so the panels stay simple.
    pub realism: bool,
    /// How bright its glow is, 1 (the colour as painted) to
    /// [`MAX_GLOW_STRENGTH`]: a game shows a glow above 1 brighter than
    /// white, so screens, lamps and lava can bloom.
    pub glow_strength: f32,
    /// Whether it is a texture that tiles, for a floor or a wall
    /// ([decision 0357](../../../docs/decisions/0357-tiling-materials.md)):
    /// strokes in the UV Editor go on from one side to the other, over all
    /// of it, and it stays as it is when UVs move over it.
    pub repeats: bool,
}

/// The brightest a texture set's glow may be made.
pub const MAX_GLOW_STRENGTH: f32 = 16.0;

impl TextureSet {
    /// An empty texture set `size` pixels across, or `None` for a size
    /// outside [`crate::image::SIZES`].
    pub fn new(size: u32) -> Option<Self> {
        crate::image::SIZES.contains(&size).then(|| Self {
            size,
            layers: Vec::new(),
            realism: false,
            glow_strength: 1.0,
            repeats: false,
        })
    }

    /// Whether it is sound: a size in range, not too many layers or
    /// groups too deep, each valid and with images of the set's size.
    pub fn is_valid(&self) -> bool {
        self.is_valid_after(None)
    }

    /// [`Self::is_valid`] for a set that was `before`, which was: the
    /// strokes it shares with that one aren't looked through again.
    pub fn is_valid_after(&self, before: Option<&TextureSet>) -> bool {
        if !(self.glow_strength.is_finite()
            && (1.0..=MAX_GLOW_STRENGTH).contains(&self.glow_strength))
        {
            return false;
        }
        fn sized(layer: &Layer, size: u32) -> bool {
            layer.image().is_none_or(|i| i.size() == size)
                && layer.mask.as_ref().is_none_or(|m| {
                    let sized = |t: &crate::Touch| {
                        t.made.size() == size && t.painted.size() == size && m.smart.is_some()
                    };
                    m.image.size() == size && m.touch.as_ref().is_none_or(sized)
                })
                && layer.channels.images().all(|i| i.size() == size)
                && layer
                    .children()
                    .is_none_or(|c| c.iter().all(|l| sized(l, size)))
        }
        crate::image::SIZES.contains(&self.size)
            && self.layers.iter().map(Layer::count).sum::<usize>() <= MAX_LAYERS
            && self.layers.iter().enumerate().all(|(i, layer)| {
                let before = before.and_then(|b| b.layers.get(i));
                layer.is_valid_after(before) && layer.depth() < MAX_DEPTH && sized(layer, self.size)
            })
    }

    /// Roughly how many bytes it takes.
    pub fn memory_size(&self) -> usize {
        size_of::<Self>() + self.layers.iter().map(Layer::memory_size).sum::<usize>()
    }

    /// A name for a new layer: `base`, or `base 2`, `base 3`... if taken.
    pub fn free_name(&self, base: &str) -> String {
        let listed = self.listed(true);
        let taken = |name: &str| {
            listed
                .iter()
                .any(|(path, _)| self.layer(path).is_some_and(|l| l.name == name))
        };
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|name| !taken(name))
            .unwrap_or_else(|| base.to_string())
    }
}

/// Every texture set in a project, by material name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaintStore {
    sets: BTreeMap<String, Arc<TextureSet>>,
    /// The project's colour palettes (decision 0183).
    palettes: Vec<crate::palette::Palette>,
    /// The picture to paint by (decision 0355).
    reference: Option<crate::Reference>,
}

impl PaintStore {
    /// The texture set of the material called `material`, if it has one.
    pub fn set(&self, material: &str) -> Option<&Arc<TextureSet>> {
        self.sets.get(material)
    }

    /// Every texture set, by material name.
    pub fn sets(&self) -> impl Iterator<Item = (&str, &Arc<TextureSet>)> {
        self.sets.iter().map(|(name, set)| (name.as_str(), set))
    }

    /// Gives `material` the texture set `set`, or none (`None`). Returns
    /// what it had.
    pub fn put(&mut self, material: &str, set: Option<Arc<TextureSet>>) -> Option<Arc<TextureSet>> {
        match set {
            Some(set) => self.sets.insert(material.to_string(), set),
            None => self.sets.remove(material),
        }
    }

    /// Whether no material has a texture set, and there are no palettes and
    /// no reference picture.
    pub fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.palettes.is_empty() && self.reference.is_none()
    }

    /// Whether no material has a texture set.
    pub fn has_no_sets(&self) -> bool {
        self.sets.is_empty()
    }

    /// The project's colour palettes.
    pub fn palettes(&self) -> &[crate::palette::Palette] {
        &self.palettes
    }

    /// Gives the project the palettes `palettes`. Returns what it had.
    pub fn set_palettes(
        &mut self,
        palettes: Vec<crate::palette::Palette>,
    ) -> Vec<crate::palette::Palette> {
        std::mem::replace(&mut self.palettes, palettes)
    }

    /// The project's reference picture, if it has one.
    pub fn reference(&self) -> Option<&crate::Reference> {
        self.reference.as_ref()
    }

    /// Gives the project the reference picture `reference`, or none.
    /// Returns what it had.
    pub fn set_reference(
        &mut self,
        reference: Option<crate::Reference>,
    ) -> Option<crate::Reference> {
        std::mem::replace(&mut self.reference, reference)
    }

    /// Whether the palettes are within the limits.
    pub fn palettes_are_valid(palettes: &[crate::palette::Palette]) -> bool {
        palettes.len() <= crate::palette::MAX_PALETTES
            && palettes.iter().all(crate::palette::Palette::is_valid)
    }

    /// Roughly how many bytes it takes.
    pub fn memory_size(&self) -> usize {
        self.sets
            .iter()
            .map(|(name, set)| name.len() + set.memory_size())
            .sum::<usize>()
            + self
                .palettes
                .iter()
                .map(|p| p.name.len() + p.colours.len() * 3)
                .sum::<usize>()
            + (self.reference.as_ref()).map_or(0, |r| r.name.len() + r.picture.memory_size())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_dab_keeps_its_place_on_the_texture() {
        let dab = DabRecord::flat(glam::Vec2::new(0.25, 0.75), 0.01, 1.0);
        assert_eq!(dab.flat_uv(), Some(glam::Vec2::new(0.25, 0.75)));
        let on_model = DabRecord {
            at: glam::Vec3::ONE,
            toward: glam::Vec3::Z,
            radius: 0.1,
            ..dab
        };
        assert_eq!(on_model.flat_uv(), None);
    }

    #[test]
    fn a_set_checks_its_layers() {
        let mut set = TextureSet::new(128).unwrap();
        assert!(set.is_valid());
        set.layers
            .push(Layer::paint("Paint", Image::new(128).unwrap()));
        assert!(set.is_valid());
        set.layers
            .push(Layer::paint("Wrong size", Image::new(64).unwrap()));
        assert!(!set.is_valid());
        set.layers.pop();
        set.layers[0].opacity = f32::NAN;
        assert!(!set.is_valid());
        set.layers[0].opacity = 1.5;
        assert!(!set.is_valid());
    }

    #[test]
    fn free_names_count_up() {
        let mut set = TextureSet::new(64).unwrap();
        assert_eq!(set.free_name("Image"), "Image");
        set.layers
            .push(Layer::paint("Image", Image::new(64).unwrap()));
        assert_eq!(set.free_name("Image"), "Image 2");
        set.layers
            .push(Layer::paint("Image 2", Image::new(64).unwrap()));
        assert_eq!(set.free_name("Image"), "Image 3");
    }

    #[test]
    fn the_store_keeps_one_set_per_material() {
        let mut store = PaintStore::default();
        assert!(store.is_empty());
        let set = Arc::new(TextureSet::new(64).unwrap());
        assert!(store.put("Wood", Some(set.clone())).is_none());
        assert!(store.put("Wood", Some(set)).is_some());
        assert_eq!(store.sets().count(), 1);
        assert!(store.set("Wood").is_some());
        assert!(store.put("Wood", None).is_some());
        assert!(store.is_empty());
    }

    #[test]
    fn sizes_outside_the_range_make_no_set() {
        assert!(TextureSet::new(1).is_none());
    }
}
