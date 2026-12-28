//! Version 120 of the project file ([decision 0346](../../../../docs/decisions/0346-unwrap-history.md)):
//! version 119's, with Unwrap History (`v43::ProjectV43::history`, stored
//! as [`HistoryV120`]): versions of the unwrap, and the painting on it as
//! it looked then. It takes the place of version 38's layout snapshots,
//! which open as versions kept by hand.
//!
//! What versions share is stored once: the points and polygons of shapes
//! that are the same ([`FormV120`]), paintings, strokes (those the
//! project's own layers still have are named by their number there), and
//! tiles. The tiles are packed already, one by one as version 115 packs
//! them, and come after the project's own in the same part of the file;
//! opening a project leaves them packed.
//!
//! An older app would drop the versions without a word on saving, so the
//! version goes up.

use super::v1::Problem;
use super::v38::{LayoutV38, layout_from_file, layout_to_file};
use super::v64::{LayerV64, TilePixels, TileV64, image_from, layer_from, layer_of};
use super::v65::{StrokeV65, strokes_from, strokes_of};
use super::v107::PackedBytes;
use super::v122::Tips;
use crate::limits::Bounded;
use glam::{Vec2, Vec3};
use mesh::kept::{FlatShape, Form, KeptShape};
use paint::kept::{KeptPaint, Packed, PackedTile};
use paint::{Image, Layer, StrokeRecord, TextureSet};
use scene::versions::versions_are_valid;
use scene::{Document, KeptObject, KeptPainting, KeptUnwrap, ObjectId, UvVersion};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use words::tr;

/// The project's Unwrap History as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct HistoryV120 {
    /// The number of its first tile in the part of the file with the
    /// tiles: as many as the project's own paint has.
    pub(crate) tiles_from: u32,
    /// The points and polygons of its shapes.
    pub(crate) forms: Bounded<FormV120>,
    /// Its shapes.
    pub(crate) shapes: Bounded<ShapeV120>,
    /// The strokes of its paintings that no layer of the project has any
    /// more.
    pub(crate) strokes: Bounded<StrokeV65>,
    /// Its paintings.
    pub(crate) paintings: Bounded<PaintingV120>,
    /// The versions, oldest first.
    pub(crate) versions: Bounded<VersionV120>,
}

/// A shape's points and polygons. The whole numbers are stored each as how
/// much it is more than the one before, which packs well.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct FormV120 {
    pub(crate) point_ids: PackedBytes,
    pub(crate) points: PackedBytes,
    pub(crate) face_ids: PackedBytes,
    pub(crate) counts: PackedBytes,
    pub(crate) corners: PackedBytes,
    pub(crate) slots: PackedBytes,
}

/// A shape: its form and how it was unwrapped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ShapeV120 {
    /// Which of the forms it has.
    pub(crate) form: u32,
    /// Each corner's UV.
    pub(crate) uvs: PackedBytes,
    /// Its seams, by their points.
    pub(crate) seams: PackedBytes,
    /// The name of its UV set.
    pub(crate) set: String,
}

/// A material's painting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PaintingV120 {
    pub(crate) size: u32,
    pub(crate) realism: bool,
    pub(crate) glow_strength: f32,
    /// Whether it is a texture that tiles (version 127).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) repeats: bool,
    /// Its layers, without their strokes.
    pub(crate) layers: Bounded<LayerV64>,
    /// The strokes on each layer and on its mask, and on those in it, layer
    /// by layer: by their number among those of the project's own layers,
    /// counted the same way material by material, and then the history's.
    pub(crate) strokes: Bounded<Bounded<u32>>,
    /// Its small picture.
    pub(crate) small: Option<Bounded<TileV64>>,
}

/// A version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct VersionV120 {
    pub(crate) id: u64,
    pub(crate) name: String,
    /// Seconds since 1970.
    pub(crate) when: Option<u64>,
    pub(crate) by_hand: bool,
    pub(crate) objects: Bounded<ObjectV120>,
    /// Each material painted, and which of the paintings.
    pub(crate) paint: Bounded<(String, u32)>,
}

/// An object in a version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ObjectV120 {
    pub(crate) id: u64,
    pub(crate) name: String,
    /// Which of the shapes it had, or (from a layout snapshot) its UVs
    /// alone.
    pub(crate) shape: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) layout: Option<LayoutV38>,
    /// Which its paint lay on, if another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) painted: Option<u32>,
    pub(crate) materials: Bounded<String>,
}

fn damaged() -> Problem {
    tr("its Unwrap History is damaged").into()
}

// ------------------------------------------------------ lists of numbers ---

/// `numbers`, each as how much it is more than the one before.
fn from_numbers(numbers: impl IntoIterator<Item = u32>) -> PackedBytes {
    let mut last = 0u32;
    let bytes = numbers.into_iter().flat_map(|n| {
        let more = n.wrapping_sub(last);
        last = n;
        more.to_le_bytes()
    });
    PackedBytes(bytes.collect())
}

fn numbers(bytes: &PackedBytes) -> Result<Vec<u32>, Problem> {
    let mut last = 0u32;
    let (four, rest) = bytes.0.as_chunks::<4>();
    let numbers = four
        .iter()
        .map(|b| {
            last = last.wrapping_add(u32::from_le_bytes(*b));
            last
        })
        .collect();
    rest.is_empty().then_some(numbers).ok_or_else(damaged)
}

fn pairs(numbers: &[u32]) -> Result<Vec<[u32; 2]>, Problem> {
    let (pairs, rest) = numbers.as_chunks::<2>();
    rest.is_empty().then(|| pairs.to_vec()).ok_or_else(damaged)
}

fn from_floats(floats: impl IntoIterator<Item = f32>) -> PackedBytes {
    PackedBytes(floats.into_iter().flat_map(f32::to_le_bytes).collect())
}

/// Lists of `N` numbers each.
fn floats<const N: usize>(bytes: &PackedBytes) -> Result<Vec<[f32; N]>, Problem> {
    let (four, rest) = bytes.0.as_chunks::<4>();
    let (each, more) = four.as_chunks::<N>();
    if !rest.is_empty() || !more.is_empty() {
        return Err(damaged());
    }
    Ok(each.iter().map(|v| v.map(f32::from_le_bytes)).collect())
}

fn form_of(form: &Form) -> FormV120 {
    let list = |list: &Vec<u32>| from_numbers(list.iter().copied());
    FormV120 {
        point_ids: list(&form.point_ids),
        points: from_floats(form.points.iter().flat_map(|p| p.to_array())),
        face_ids: list(&form.face_ids),
        counts: list(&form.counts),
        corners: list(&form.corners),
        slots: list(&form.slots),
    }
}

fn form_from(stored: &FormV120) -> Result<Form, Problem> {
    let form = Form {
        point_ids: numbers(&stored.point_ids)?,
        points: floats::<3>(&stored.points)?
            .into_iter()
            .map(Vec3::from_array)
            .collect(),
        face_ids: numbers(&stored.face_ids)?,
        counts: numbers(&stored.counts)?,
        corners: numbers(&stored.corners)?,
        slots: numbers(&stored.slots)?,
    };
    // The room its mesh takes goes by its highest numbers, whatever a
    // small file says those are.
    if form.room() > crate::limits::MAX_MEMORY / 4
        || form.face_ids.len() > crate::limits::MAX_POLYGONS
    {
        return Err(tr(crate::limits::TOO_MUCH).into());
    }
    Ok(form)
}

// ------------------------------------------------------ layers in order ---

/// The lists of tiles of `layers`' images, in the order
/// `paint::kept::Packed::images` has them.
fn tile_lists<'a>(layers: &'a mut Bounded<LayerV64>, out: &mut Vec<&'a mut Bounded<TileV64>>) {
    for layer in layers.iter_mut() {
        let no_paint = layer.fill.is_some() || layer.change.is_some();
        match &mut layer.children {
            Some(children) => tile_lists(children, out),
            None if no_paint => {}
            None => out.push(&mut layer.tiles),
        }
        if let Some(mask) = &mut layer.mask {
            out.push(&mut mask.tiles);
            out.extend(&mut mask.touch);
        }
        if let Some(c) = &mut layer.channels {
            let parts = [&mut c.roughness, &mut c.metal, &mut c.glow, &mut c.height];
            let painted = parts.into_iter().flatten().filter(|p| p.fill.is_none());
            out.extend(painted.map(|p| &mut p.tiles));
        }
    }
}

/// A layer's or mask's strokes.
type Strokes = Vec<Arc<StrokeRecord>>;

/// The strokes on each of `layers` and on its mask, and on those in it.
fn stroke_lists<'a>(layers: &'a mut [Layer], out: &mut Vec<&'a mut Strokes>) {
    for layer in layers {
        out.push(&mut layer.strokes);
        if let Some(mask) = &mut layer.mask {
            out.push(&mut mask.strokes);
        }
        if let paint::Content::Group(children) = &mut layer.content {
            stroke_lists(children, out);
        }
    }
}

/// Every stroke on the project's own layers, in the order of
/// [`stroke_lists`], material by material.
pub(crate) fn own_strokes(document: &Document) -> Vec<Arc<StrokeRecord>> {
    let mut out = Vec::new();
    for (_, set) in document.scene().paint().sets() {
        strokes_on(&set.layers, &mut out);
    }
    out
}

/// Every stroke on `layers`, on their masks and on those in them, into
/// `out`.
pub(crate) fn strokes_on(layers: &[Layer], out: &mut Vec<Arc<StrokeRecord>>) {
    for layer in layers {
        out.extend(layer.strokes.iter().cloned());
        out.extend(layer.mask.iter().flat_map(|m| m.strokes.iter().cloned()));
        strokes_on(layer.children().map_or(&[], Vec::as_slice), out);
    }
}

// --------------------------------------------------------------- saving ---

/// What is stored once for all versions, as it is gathered.
#[derive(Default)]
struct Gathered {
    forms: Vec<Arc<Form>>,
    shapes: Vec<Arc<FlatShape>>,
    paintings: Vec<Arc<Packed>>,
    stored: Vec<PaintingV120>,
    /// Each stroke's number, by where it is: those of the project's own
    /// layers (`own_strokes` of them), then `strokes`.
    known: HashMap<*const StrokeRecord, u32>,
    own_strokes: usize,
    strokes: Vec<Arc<StrokeRecord>>,
    tiles: Vec<PackedTile>,
    tile_numbers: HashMap<*const Vec<u8>, u32>,
}

/// The place of `item` in `list`, added to it if it isn't there.
fn place_in<T: ?Sized>(list: &mut Vec<Arc<T>>, item: &Arc<T>) -> u32 {
    let at = list.iter().position(|i| Arc::ptr_eq(i, item));
    at.unwrap_or_else(|| {
        list.push(Arc::clone(item));
        list.len() - 1
    }) as u32
}

impl Gathered {
    fn shape(&mut self, shape: &KeptShape) -> Option<u32> {
        let flat = shape.put_away(&self.shapes)?;
        let _ = place_in(&mut self.forms, &flat.form);
        Some(place_in(&mut self.shapes, &flat))
    }

    /// The number of `packed`'s painting, its tiles numbered from `from`.
    fn painting(&mut self, packed: &Arc<Packed>, from: usize) -> u32 {
        let number = place_in(&mut self.paintings, packed);
        if number as usize == self.stored.len() {
            let stored = self.store(packed, from);
            self.stored.push(stored);
        }
        number
    }

    fn store(&mut self, packed: &Packed, from: usize) -> PaintingV120 {
        let mut bare = packed.bare.clone();
        let mut lists = Vec::new();
        stroke_lists(&mut bare.layers, &mut lists);
        let mut strokes = Vec::new();
        for list in lists {
            let own = std::mem::take(list);
            let numbers = own.iter().map(|stroke| {
                let next = (self.own_strokes + self.strokes.len()) as u32;
                *self.known.entry(Arc::as_ptr(stroke)).or_insert_with(|| {
                    self.strokes.push(Arc::clone(stroke));
                    next
                })
            });
            strokes.push(numbers.collect());
        }
        let mut layers: Bounded<LayerV64> = bare.layers.iter().map(layer_of).collect();
        let mut lists = Vec::new();
        tile_lists(&mut layers, &mut lists);
        for (list, tiles) in lists.into_iter().zip(&packed.images) {
            *list = tiles
                .iter()
                .map(|(index, tile)| {
                    let next = (from + self.tiles.len()) as u32;
                    let number = self.tile_numbers.entry(Arc::as_ptr(tile));
                    let number = *number.or_insert_with(|| {
                        self.tiles.push(Arc::clone(tile));
                        next
                    });
                    TileV64 {
                        index: *index,
                        pixels: TilePixels::Stored(number),
                    }
                })
                .collect();
        }
        PaintingV120 {
            size: bare.size,
            realism: bare.realism,
            glow_strength: bare.glow_strength,
            repeats: bare.repeats,
            layers,
            strokes: strokes.into(),
            small: packed.small.as_ref().map(super::v64::tiles_of),
        }
    }
}

/// The history to store for `document`, whose own paint has `from` tiles,
/// and its tiles, packed; `None` when it has no versions.
pub(crate) fn history_of(
    document: &Document,
    from: usize,
) -> Option<(HistoryV120, Vec<PackedTile>)> {
    let versions = document.scene().versions();
    if versions.is_empty() {
        return None;
    }
    let mut all = Gathered::default();
    // (A stroke on several layers is known by the first.)
    let own = own_strokes(document);
    all.own_strokes = own.len();
    for (number, stroke) in own.iter().enumerate() {
        all.known
            .entry(Arc::as_ptr(stroke))
            .or_insert(number as u32);
    }
    let stored = versions
        .iter()
        .map(|v| VersionV120 {
            id: v.id,
            name: v.name.clone(),
            when: v.when,
            by_hand: v.by_hand,
            objects: v
                .objects
                .iter()
                .map(|o| {
                    let (shape, layout) = match &o.unwrap {
                        KeptUnwrap::Shape(shape) => (all.shape(shape), None),
                        KeptUnwrap::Layout(layout) => (None, Some(layout_to_file(layout))),
                    };
                    ObjectV120 {
                        id: o.id.get(),
                        name: o.name.clone(),
                        shape,
                        layout,
                        painted: o.painted.as_ref().and_then(|p| all.shape(p)),
                        materials: o.materials.clone().into(),
                    }
                })
                .collect(),
            paint: v
                .paint
                .iter()
                .map(|p| (p.material.clone(), all.painting(&p.paint.pack(&[]), from)))
                .collect(),
        })
        .collect();
    let shapes = all.shapes.iter().map(|flat| ShapeV120 {
        form: all
            .forms
            .iter()
            .position(|f| Arc::ptr_eq(f, &flat.form))
            .unwrap_or_default() as u32,
        uvs: from_floats(flat.uvs.iter().flat_map(|uv| uv.to_array())),
        seams: from_numbers(flat.seams.iter().flatten().copied()),
        set: flat.set.clone(),
    });
    let history = HistoryV120 {
        tiles_from: from as u32,
        shapes: shapes.collect(),
        forms: all.forms.iter().map(|f| form_of(f)).collect(),
        strokes: strokes_of(&all.strokes),
        paintings: all.stored.into(),
        versions: stored,
    };
    Some((history, all.tiles))
}

// -------------------------------------------------------------- opening ---

/// `document` with the stored history, checked, its tiles `kept` numbered
/// from `from` on.
pub(crate) fn with_history(
    document: Document,
    stored: Option<HistoryV120>,
    from: u32,
    kept: &[PackedTile],
    tips: &Tips,
) -> Result<Document, Problem> {
    let Some(stored) = stored else {
        return Ok(document);
    };
    let forms = stored
        .forms
        .iter()
        .map(|f| form_from(f).map(Arc::new))
        .collect::<Result<Vec<_>, _>>()?;
    let mut shapes = Vec::new();
    for s in stored.shapes {
        let flat = FlatShape {
            form: Arc::clone(forms.get(s.form as usize).ok_or_else(damaged)?),
            uvs: floats::<2>(&s.uvs)?
                .into_iter()
                .map(Vec2::from_array)
                .collect(),
            seams: pairs(&numbers(&s.seams)?)?,
            set: s.set,
        };
        shapes.push(Arc::new(KeptShape::from_flat(flat).ok_or_else(damaged)?));
    }
    // The strokes as they were numbered.
    let mut strokes = own_strokes(&document);
    strokes.extend(strokes_from(stored.strokes, tips)?);
    let mut paintings = Vec::new();
    for p in stored.paintings {
        paintings.push(Arc::new(painting_from(p, (&strokes, tips), from, kept)?));
    }
    let shape = |number: Option<u32>| -> Result<Option<Arc<KeptShape>>, Problem> {
        number
            .map(|n| shapes.get(n as usize).cloned().ok_or_else(damaged))
            .transpose()
    };
    let mut versions = Vec::new();
    for v in stored.versions {
        let mut objects = Vec::new();
        for o in v.objects {
            objects.push(KeptObject {
                id: ObjectId::from_raw(o.id),
                name: o.name,
                unwrap: match (shape(o.shape)?, o.layout) {
                    (Some(shape), None) => KeptUnwrap::Shape(shape),
                    (None, Some(layout)) => KeptUnwrap::Layout(Arc::new(layout_from_file(layout)?)),
                    _ => return Err(damaged()),
                },
                painted: shape(o.painted)?,
                materials: o.materials.0,
            });
        }
        let paint = v
            .paint
            .into_iter()
            .map(|(material, n)| {
                let paint = Arc::clone(paintings.get(n as usize).ok_or_else(damaged)?);
                Ok(KeptPainting { material, paint })
            })
            .collect::<Result<Vec<_>, Problem>>()?;
        versions.push(UvVersion {
            id: v.id,
            name: v.name,
            when: v.when,
            by_hand: v.by_hand,
            objects,
            paint,
        });
    }
    if !versions_are_valid(&versions) {
        return Err(damaged());
    }
    Ok(document.with_versions(versions))
}

/// A stored painting, checked.
fn painting_from(
    mut stored: PaintingV120,
    (strokes, tips): (&[Arc<StrokeRecord>], &Tips),
    from: u32,
    kept: &[PackedTile],
) -> Result<KeptPaint, Problem> {
    let mut lists = Vec::new();
    tile_lists(&mut stored.layers, &mut lists);
    let mut images = Vec::new();
    for list in lists {
        let tiles = std::mem::take(&mut list.0).into_iter().map(|tile| {
            let TilePixels::Stored(number) = tile.pixels else {
                return Err(damaged());
            };
            let at = number.checked_sub(from).ok_or_else(damaged)? as usize;
            Ok((tile.index, Arc::clone(kept.get(at).ok_or_else(damaged)?)))
        });
        images.push(tiles.collect::<Result<Vec<_>, Problem>>()?);
    }
    let mut bare = TextureSet::new(stored.size).ok_or_else(damaged)?;
    bare.realism = stored.realism;
    bare.glow_strength = stored.glow_strength;
    bare.repeats = stored.repeats;
    for layer in stored.layers {
        bare.layers.push(layer_from(layer, (stored.size, tips), 0)?);
    }
    let mut lists = Vec::new();
    stroke_lists(&mut bare.layers, &mut lists);
    if lists.len() != stored.strokes.len() {
        return Err(damaged());
    }
    for (list, numbers) in lists.into_iter().zip(stored.strokes) {
        let known = |n: u32| strokes.get(n as usize).cloned().ok_or_else(damaged);
        *list = numbers.into_iter().map(known).collect::<Result<_, _>>()?;
    }
    let small: Option<Image> = stored
        .small
        .map(|tiles| image_from(tiles, paint::kept::SMALL))
        .transpose()?;
    KeptPaint::from_packed(Packed {
        bare,
        images,
        small,
    })
    .ok_or_else(damaged)
}
