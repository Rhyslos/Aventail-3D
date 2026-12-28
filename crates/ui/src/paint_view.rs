//! What the views show of the project's painting ([decision 0177](../../../docs/decisions/0177-texture-painter-plan.md)):
//! each texture set's layers mixed into one image, kept up to date tile by
//! tile, and a key naming each texture set for the GPU.
//!
//! A change of a few tiles (a stroke) is mixed before the frame is drawn.
//! One of a whole big texture (a layer's opacity, a project opened) would
//! hold the window up for a second or more, so a small copy is mixed and
//! shown at once ([`small`]) and the whole texture away from the interface
//! thread, once the set has been left alone for a moment
//! ([decision 0330](../../../docs/decisions/0330-long-work-in-the-background.md)).

use crate::background::Task;
use paint::{Coverage, Image, PaintStore, TextureSet};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) mod covers;
mod mix;
mod small;

use mix::{Mix, Soon, Wanted};

/// A texture set's mixed image, as the views show it.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedTexture {
    /// Its key for the GPU ([`texture_key`]).
    pub key: u64,
    /// The material it belongs to.
    pub material: String,
    /// The material's own colour, which it is laid over (sRGB, 0 to 1).
    pub colour: [f32; 3],
    /// Its layers mixed over that colour, as the export writes them
    /// ([`paint::Laid`]): nothing is see-through. The alpha says which
    /// texels UV pieces cover, for a renderer's smaller copies; an alpha
    /// card's (the Material mode's preview), how solid it is. Unchanged
    /// tiles are shared with the last image, so a renderer can upload only
    /// the tiles that aren't.
    pub image: Image,
    /// With the realism channels (decision 0207): roughness in red, metal
    /// in green and height in blue over their standard values, and the
    /// glow. Unchanged tiles are shared, and the alpha is, as for the
    /// colour.
    pub realism: Option<RealismMaps>,
}

/// A texture set's realism channels as the views get them (decision
/// 0207).
#[derive(Debug, Clone, PartialEq)]
pub struct RealismMaps {
    /// Roughness (red), metal (green) and height (blue).
    pub surface: Image,
    /// The light given off (sRGB, black where nothing glows).
    pub glow: Image,
}

/// The key naming the texture set of material `material`: the same name
/// always gives the same key, and never 0 (which means "no texture").
pub fn texture_key(material: &str) -> u64 {
    // FNV-1a: small, and the same on every run.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in material.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash.max(1)
}

/// The key of the texture set of `material` over the `n`th of its
/// materials' colours ([`OnShapes::colours`]).
pub(crate) fn laid_key(material: &str, n: usize) -> u64 {
    match n {
        0 => texture_key(material),
        // (No material's name holds this character.)
        _ => texture_key(&format!("{material}\u{0}{n}")),
    }
}

/// A baked map laid over a texture set's paint in the views, as a guide
/// (decision 0193).
#[derive(Debug, Clone)]
pub(crate) struct Guide {
    /// The map.
    pub(crate) image: Image,
    /// How strongly it shows, 0 to 1.
    pub(crate) opacity: f32,
    /// How it mixes with the paint.
    pub(crate) blend: paint::Blend,
}

/// The guides shown, by material, the one layer shown if only one is
/// (decision 0341), and a number that goes up whenever they change (so the
/// views know to show them again).
#[derive(Debug, Clone, Default)]
pub(crate) struct Guides {
    pub(crate) revision: u64,
    /// The same for the baked maps alone: those laid over a painting stay
    /// as they are while something else here changes.
    pub(crate) maps: u64,
    pub(crate) by_material: HashMap<String, Guide>,
    /// The material and layer.
    pub(crate) only: Option<(String, paint::LayerPath)>,
    /// A material, and the texture set shown in place of the project's own:
    /// with a line or a shape that isn't painted yet
    /// ([decision 0350](../../../docs/decisions/0350-clean-lines-and-shapes.md)).
    pub(crate) tried: Option<(String, Arc<TextureSet>)>,
    /// The one object that shows it, if others have the material too and
    /// won't once it is painted: it gets its own then (decision 0232).
    pub(crate) tried_on: Option<scene::ObjectId>,
}

impl Guides {
    /// Shows only `layer` of its material, or every layer.
    pub(crate) fn show_only(&mut self, layer: Option<(String, paint::LayerPath)>) {
        if self.only != layer {
            self.only = layer;
            self.revision += 1;
        }
    }

    /// Shows `tried` in place of the set the project has for its material,
    /// or what the project has.
    pub(crate) fn try_out(
        &mut self,
        tried: Option<&(String, Arc<TextureSet>)>,
        on: Option<scene::ObjectId>,
    ) {
        let on = on.filter(|_| tried.is_some());
        let same = self.tried_on == on
            && match (&self.tried, tried) {
                (Some(a), Some(b)) => a.0 == b.0 && Arc::ptr_eq(&a.1, &b.1),
                (None, None) => true,
                _ => false,
            };
        if !same {
            self.tried = tried.cloned();
            self.tried_on = on;
            self.revision += 1;
        }
    }

    /// The paintings as the views show them: `paint`, with what is tried
    /// out in it.
    pub(crate) fn shown_in<'a>(&self, paint: &'a PaintStore) -> std::borrow::Cow<'a, PaintStore> {
        match &self.tried {
            None => std::borrow::Cow::Borrowed(paint),
            Some((material, set)) => {
                let mut with = paint.clone();
                let name = match self.tried_on {
                    Some(_) => TRIED_ON_ONE,
                    None => material,
                };
                with.put(name, Some(Arc::clone(set)));
                std::borrow::Cow::Owned(with)
            }
        }
    }

    /// The materials object `id` shows, of its `list`: with what is tried
    /// out on it alone in place of its material.
    pub(crate) fn materials_on(
        &self,
        id: scene::ObjectId,
        mut list: Vec<scene::Material>,
    ) -> Vec<scene::Material> {
        if let (Some((material, _)), Some(on)) = (&self.tried, self.tried_on)
            && on == id
        {
            for m in list.iter_mut().filter(|m| m.name == *material) {
                m.name = TRIED_ON_ONE.to_string();
            }
        }
        list
    }

    /// Gives the textures of what is tried out on one object the name of
    /// its material, before any others of that name.
    fn name_what_is_tried(&self, textures: &mut Vec<PaintedTexture>) {
        if let (Some((material, _)), Some(_)) = (&self.tried, self.tried_on) {
            let (mut tried, rest): (Vec<_>, Vec<_>) =
                (std::mem::take(textures).into_iter()).partition(|t| t.material == TRIED_ON_ONE);
            tried
                .iter_mut()
                .for_each(|t| t.material.clone_from(material));
            tried.extend(rest);
            *textures = tried;
        }
    }
}

/// The name of the texture set tried out on one object alone: none a
/// material can have.
const TRIED_ON_ONE: &str = "\u{1}tried";

/// A texture set as only one of its layers shows it, and what that was
/// made from: the same picture while neither changes.
#[derive(Debug)]
struct OnlyOne {
    of: Arc<TextureSet>,
    path: paint::LayerPath,
    set: Arc<TextureSet>,
}

/// How a texture set lies on the shapes shown with it.
#[derive(Debug, Clone)]
pub(crate) struct OnShapes {
    /// The colours of its materials (sRGB, 0 to 1), each once: nearly
    /// always one, but materials of one name share the paint whatever
    /// their colours.
    pub(crate) colours: Vec<[f32; 3]>,
    /// The texels the shapes' UV pieces cover, once known.
    pub(crate) cover: Option<Arc<Coverage>>,
}

impl Default for OnShapes {
    fn default() -> Self {
        Self {
            colours: vec![scene::Material::standard().color],
            cover: None,
        }
    }
}

/// A texture set's mix, kept up to date.
#[derive(Debug, Default)]
struct Shown {
    /// What is to be shown now.
    wanted: Option<Wanted>,
    /// The whole mix, unless it is away being brought up to date.
    whole: Option<Mix>,
    /// Its work on another thread.
    away: Option<Task<Mix>>,
    /// Whether the whole mix is behind, and since when what is wanted has
    /// been as it is.
    behind: Option<Instant>,
    /// The small copy shown meanwhile.
    small: Option<(small::SmallCopies, Mix)>,
    /// Whether some of a stroke's tiles still wait for the next frame.
    in_parts: bool,
}

/// Up to this many layers are laid on, all tiles together, before the
/// frame is drawn ([`paint::Composite::work_to`]): some 25 ms on a slow computer.
pub(crate) const AT_ONCE: usize = 3000;

/// How long a frame goes on mixing what a stroke changed when it is more
/// than is quick, before the rest waits for the next.
const A_PART: Duration = Duration::from_millis(40);

/// How long a set must be left alone before its whole texture is mixed:
/// while a slider moves, only the small copy is.
const LEFT_ALONE: Duration = Duration::from_millis(120);

/// Every texture set's mix, made again only where its layers changed.
#[derive(Debug)]
pub(crate) struct Composites {
    sets: HashMap<String, Shown>,
    /// The set shown with one layer alone.
    only: Option<OnlyOne>,
    /// Its material, and its whole mix as it was, kept to be there at once
    /// when all its layers show again.
    aside: Option<(String, Shown)>,
    /// The most mixed at once ([`AT_ONCE`]). Tests of everything else mix
    /// it all.
    pub(crate) at_once: usize,
}

impl Default for Composites {
    fn default() -> Self {
        Self {
            sets: HashMap::new(),
            only: None,
            aside: None,
            at_once: if cfg!(test) { usize::MAX } else { AT_ONCE },
        }
    }
}

impl Shown {
    /// Takes the whole mix back if its work is over, waiting `patience`.
    /// Whether it came back.
    fn take_back(&mut self, patience: Duration) -> bool {
        let Some(done) = self.away.as_ref().and_then(|task| task.finished(patience)) else {
            return false;
        };
        self.away = None;
        // One that went wrong is mixed afresh, the small copy shown
        // meanwhile; the same again would only go wrong again, so nothing
        // more is tried until the set changes.
        match done {
            Ok(mix) => self.whole = Some(mix),
            Err(_) => self.behind = None,
        }
        true
    }

    /// Brought up to `wanted` as far as is quick, and the rest shown
    /// small.
    fn update(&mut self, wanted: Wanted, at_once: usize) {
        let new = self.wanted.as_ref().is_none_or(|w| !w.is(&wanted));
        if !new && self.away.is_none() && self.behind.is_none() && !self.in_parts {
            return;
        }
        self.in_parts = false;
        if new && let Some(task) = &self.away {
            // For another set now: it stops after a few tiles.
            task.watch().stop();
            self.take_back(Duration::from_millis(20));
        }
        let wanted = self.wanted.insert(wanted).clone();
        if self.away.is_none() {
            let mut whole = match self.whole.take().or_else(|| Mix::empty(wanted.set.size)) {
                Some(whole) => whole,
                None => return,
            };
            // (One too small for a small copy is quick enough as it is, and
            // one shown small already goes on so.)
            let soon = match small::times_smaller(wanted.set.size) {
                None => Soon::AtOnce,
                Some(_) => whole.how_soon(&wanted, at_once),
            };
            if soon == Soon::AtOnce || (soon == Soon::InParts && self.small.is_none()) {
                // What a stroke changed shows where it is mixed already,
                // and the rest a frame later: better than the whole
                // painting blurred for a moment.
                let since = Instant::now();
                let out_of_time = std::cell::Cell::new(false);
                whole.update_while(&wanted, &|| {
                    let on = soon == Soon::AtOnce || since.elapsed() < A_PART;
                    out_of_time.set(out_of_time.get() | !on);
                    on
                });
                self.in_parts = out_of_time.get();
                self.whole = Some(whole);
                self.behind = None;
                self.small = None;
                return;
            }
            self.whole = Some(whole);
        }
        if new || self.behind.is_none() {
            self.behind = Some(Instant::now());
            self.mix_small(&wanted);
        }
    }

    /// Mixes the small copy of what is `wanted`, if it has one.
    fn mix_small(&mut self, wanted: &Wanted) {
        let Some(times) = small::times_smaller(wanted.set.size) else {
            return;
        };
        let (mut copies, mix) = self.small.take().unzip();
        let copies = copies.get_or_insert_default();
        let Some(set) = copies.of(&wanted.set, times) else {
            return;
        };
        let Some(mut mix) = mix.or_else(|| Mix::empty(set.size)) else {
            return;
        };
        // The guide is made as small.
        let guide = wanted.guide.as_ref().and_then(|(revision, guide)| {
            let image = (guide.image.size() == wanted.set.size)
                .then(|| copies.image("guide", &guide.image, times))??;
            Some((
                *revision,
                Guide {
                    image,
                    ..guide.clone()
                },
            ))
        });
        let small = Wanted {
            set: Arc::new(set),
            guide,
            colours: wanted.colours.clone(),
            cover: copies.cover(wanted.cover.as_ref(), times),
        };
        mix.update_while(&small, &|| true);
        self.small = Some((std::mem::take(copies), mix));
    }

    /// Starts mixing the whole texture away from the interface thread once
    /// the set has been left alone for a while.
    fn send_away(&mut self) {
        if self.away.is_some() || self.behind.is_none_or(|since| since.elapsed() < LEFT_ALONE) {
            return;
        }
        let (Some(mut whole), Some(wanted)) = (self.whole.take(), self.wanted.clone()) else {
            return;
        };
        self.away = Some(Task::start(move || {
            whole.update_while(&wanted, &|| !mesh::watch::stopped());
            whole
        }));
    }

    /// What the views show now.
    fn picture(&self) -> Option<&Mix> {
        match (&self.small, &self.whole) {
            (Some((_, small)), _) => Some(small),
            (None, whole) => whole.as_ref(),
        }
    }
}

/// Whether two tiles are the very same.
fn same_tile(a: Option<&paint::Tile>, b: Option<&paint::Tile>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl Composites {
    /// About how many bytes the mixes take (decision 0267).
    pub(crate) fn memory_size(&self) -> u64 {
        self.sets
            .values()
            .chain(self.aside.iter().map(|(_, whole)| whole))
            .map(|shown| {
                let whole = shown.whole.as_ref().map_or(0, Mix::memory_size);
                let small = shown
                    .small
                    .as_ref()
                    .map_or(0, |(copies, mix)| copies.memory_size() + mix.memory_size());
                (whole + small) as u64
            })
            .sum()
    }

    /// Whether nothing is mixed.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    /// Whether a whole texture is still to be mixed.
    pub(crate) fn busy(&self) -> bool {
        self.sets
            .values()
            .any(|s| s.away.is_some() || s.behind.is_some() || s.in_parts)
    }

    /// Each frame: takes in the whole textures mixed since, and starts
    /// those whose sets have been left alone. Whether there is something
    /// new to show ([`Self::update`]).
    pub(crate) fn collect(&mut self) -> bool {
        let mut any = false;
        for shown in self.sets.values_mut() {
            if shown.take_back(Duration::ZERO) || shown.in_parts {
                any = true;
            } else {
                shown.send_away();
            }
        }
        any
    }

    /// Puts the mix of the material with one layer shown alone aside, or
    /// takes it back.
    fn put_aside(&mut self, guides: &Guides) {
        let alone = (guides.only.as_ref())
            .filter(|_| self.only.is_some())
            .map(|(material, _)| material);
        if self.aside.as_ref().map(|(material, _)| material) == alone {
            return;
        }
        if let Some((material, whole)) = self.aside.take() {
            self.sets.insert(material, whole);
        }
        if let Some(material) = alone {
            let whole = self.sets.remove(material).unwrap_or_default();
            self.aside = Some((material.clone(), whole));
        }
    }

    /// The pictures of `paint`'s texture sets as they lie `on` their
    /// shapes, updated from what they were, with `guides` laid over; none
    /// for the materials `unused` by any object.
    pub(crate) fn update(
        &mut self,
        paint: &PaintStore,
        guides: &Guides,
        on: &HashMap<String, OnShapes>,
        unused: &[String],
    ) -> Vec<PaintedTexture> {
        self.sets
            .retain(|material, _| paint.set(material).is_some() && !unused.contains(material));
        self.only = (guides.only.as_ref()).and_then(|(material, path)| {
            let of = paint.set(material)?;
            let kept = (self.only.take()).filter(|o| Arc::ptr_eq(&o.of, of) && o.path == *path);
            kept.or_else(|| {
                Some(OnlyOne {
                    of: Arc::clone(of),
                    path: path.clone(),
                    set: Arc::new(of.only(path)?),
                })
            })
        });
        self.put_aside(guides);
        let mut out = Vec::new();
        let usual = OnShapes::default();
        for (material, set) in paint.sets() {
            // What no object shows takes no time and no room.
            if unused.iter().any(|u| u == material) {
                continue;
            }
            let shown = self.sets.entry(material.to_string()).or_default();
            let shapes = on.get(material).unwrap_or(&usual);
            let guide = guides.by_material.get(material);
            let alone = (self.only.as_ref()).filter(|only| Arc::ptr_eq(&only.of, set));
            let wanted = Wanted {
                set: Arc::clone(alone.map_or(set, |only| &only.set)),
                guide: guide.map(|g| (guides.maps, g.clone())),
                colours: shapes.colours.clone(),
                cover: shapes.cover.clone(),
            };
            shown.update(wanted, self.at_once);
            let Some(mix) = shown.picture() else {
                continue;
            };
            let (images, realism) = mix.pictures();
            for (n, (image, colour)) in images.into_iter().zip(&shapes.colours).enumerate() {
                out.push(PaintedTexture {
                    key: laid_key(material, n),
                    material: material.to_string(),
                    colour: *colour,
                    image,
                    realism: realism.clone(),
                });
            }
        }
        guides.name_what_is_tried(&mut out);
        out
    }
}

/// Whether `set`'s realism channels are shown: it uses them, or a layer
/// changes one.
fn uses_realism(set: &TextureSet) -> bool {
    set.realism || paint::channel::any_channels(&set.layers)
}

/// Tile `index` of `base` with `guide` laid over.
fn guide_tile(base: &Image, guide: &Guide, index: usize) -> Option<paint::Tile> {
    let Some(over) = guide.image.tile(index) else {
        return base.tile(index).cloned();
    };
    let mut pixels = match base.tile(index) {
        Some(tile) => tile.to_vec(),
        None => vec![0; paint::TILE_BYTES],
    };
    for (dst, src) in pixels.chunks_exact_mut(4).zip(over.chunks_exact(4)) {
        // Where the guide covers the surface (unpainted parts get it over
        // the material's own colour).
        if src[3] == 0 {
            continue;
        }
        paint::blend::over(dst, src, guide.opacity.clamp(0.0, 1.0), guide.blend);
    }
    Some(Arc::new(pixels))
}

#[cfg(test)]
mod tests;
