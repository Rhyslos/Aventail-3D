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
use paint::{Channel, Composite, Image, MixWork, PaintStore, TextureSet};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod small;

/// A texture set's mixed image, as the views show it.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedTexture {
    /// Its key for the GPU ([`texture_key`]).
    pub key: u64,
    /// The material it belongs to.
    pub material: String,
    /// Its layers mixed. Unchanged tiles are shared with the last image,
    /// so a renderer can upload only the tiles that aren't.
    pub image: Image,
    /// With the realism channels (decision 0207): roughness in red and
    /// metal in green over their standard values, opaque, and the glow.
    /// Unchanged tiles are shared as for the colour.
    pub realism: Option<RealismMaps>,
}

/// A texture set's realism channels as the views get them (decision
/// 0207).
#[derive(Debug, Clone, PartialEq)]
pub struct RealismMaps {
    /// Roughness (red) and metal (green), opaque.
    pub surface: Image,
    /// The light given off (sRGB, alpha where it glows).
    pub glow: Image,
}

/// The realism channels' mixes of one texture set.
#[derive(Debug)]
struct ChannelMixes {
    roughness: Composite,
    metal: Composite,
    glow: Composite,
    height: Composite,
    surface: Image,
    /// The surface's tiles whose channels were mixed since it was packed.
    unpacked: BTreeSet<usize>,
}

impl ChannelMixes {
    /// Nothing mixed yet, for sets `size` pixels across.
    fn empty(size: u32) -> Option<Self> {
        let surface = Image::new(size)?;
        Some(Self {
            roughness: Composite::empty(size)?,
            metal: Composite::empty(size)?,
            glow: Composite::empty(size)?,
            height: Composite::empty(size)?,
            unpacked: (0..surface.tile_count()).collect(),
            surface,
        })
    }

    /// About how much there is to mix to bring it up to `set`
    /// ([`Composite::work_to`]).
    fn work_to(&self, set: &TextureSet) -> MixWork {
        [
            (Channel::Roughness, &self.roughness),
            (Channel::Metal, &self.metal),
            (Channel::Glow, &self.glow),
            (Channel::Height, &self.height),
        ]
        .into_iter()
        .map(|(channel, mix)| mix.work_to(&paint::channel::channel_view(set, channel)))
        .fold(MixWork::default(), both)
    }

    /// Brought up to date with `set`, as long as `go_on` says so: only the
    /// changed tiles packed again.
    fn update_while(&mut self, set: &TextureSet, go_on: &dyn Fn() -> bool) {
        if self.surface.size() != set.size {
            let Some(afresh) = Self::empty(set.size) else {
                return;
            };
            *self = afresh;
        }
        let view = |c| paint::channel::channel_view(set, c);
        for (channel, mix) in [
            (Channel::Roughness, &mut self.roughness),
            (Channel::Metal, &mut self.metal),
            (Channel::Height, &mut self.height),
        ] {
            self.unpacked
                .extend(mix.update_while(&view(channel), go_on));
        }
        self.glow.update_while(&view(Channel::Glow), go_on);
        while go_on()
            && let Some(index) = self.unpacked.pop_first()
        {
            let tile = self.packed(index);
            self.surface.set_tile(index, Some(tile));
        }
    }

    fn maps(&self) -> RealismMaps {
        RealismMaps {
            surface: self.surface.clone(),
            glow: self.glow.image().clone(),
        }
    }

    /// Tile `index` of the roughness, metal and height mixes packed into
    /// one: each over its standard value, roughness in red, metal in
    /// green, height in blue (decision 0211).
    fn packed(&self, index: usize) -> paint::Tile {
        let rough = self.roughness.image().tile(index);
        let metal = self.metal.image().tile(index);
        let height = self.height.image().tile(index);
        let mut out = vec![0u8; paint::TILE_BYTES];
        for (i, texel) in out.chunks_exact_mut(4).enumerate() {
            let at = |tile: Option<&paint::Tile>| {
                tile.map_or([0; 4], |t| {
                    [t[i * 4], t[i * 4 + 1], t[i * 4 + 2], t[i * 4 + 3]]
                })
            };
            let r = paint::channel::over_standard(Channel::Roughness, at(rough));
            let m = paint::channel::over_standard(Channel::Metal, at(metal));
            let h = paint::channel::over_standard(Channel::Height, at(height));
            texel.copy_from_slice(&[r[0], m[0], h[0], 255]);
        }
        Arc::new(out)
    }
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

/// The guides shown, by material, and a number that goes up whenever
/// they change (so the views know to show them again).
#[derive(Debug, Clone, Default)]
pub(crate) struct Guides {
    pub(crate) revision: u64,
    pub(crate) by_material: HashMap<String, Guide>,
}

/// A texture set's layers mixed: its colour, and its realism channels
/// while it uses them.
#[derive(Debug)]
struct Mix {
    colour: Composite,
    channels: Option<ChannelMixes>,
}

impl Mix {
    fn empty(size: u32) -> Option<Self> {
        Some(Self {
            colour: Composite::empty(size)?,
            channels: None,
        })
    }

    /// About how much there is to mix to bring it up to `set`.
    fn work_to(&self, set: &TextureSet) -> MixWork {
        let channels = match &self.channels {
            _ if !uses_realism(set) => MixWork::default(),
            Some(mixes) => mixes.work_to(set),
            None => ChannelMixes::empty(set.size).map_or_else(Default::default, |m| m.work_to(set)),
        };
        both(self.colour.work_to(set), channels)
    }

    /// Whether bringing it up to `set` is quick enough to do before the
    /// frame is drawn: no more than `at_once` layers to lay on, or, as for
    /// a stroke, only here and there on the texture.
    fn is_quick(&self, set: &TextureSet, at_once: usize) -> bool {
        let work = self.work_to(set);
        work.layers <= at_once || work.tiles * 8 <= self.colour.image().tile_count()
    }

    /// Brought up to date with `set`, as long as `go_on` says so.
    fn update_while(&mut self, set: &TextureSet, go_on: &dyn Fn() -> bool) {
        self.colour.update_while(set, go_on);
        if !uses_realism(set) {
            self.channels = None;
            return;
        }
        if self.channels.is_none() {
            self.channels = ChannelMixes::empty(set.size);
        }
        if let Some(mixes) = &mut self.channels {
            mixes.update_while(set, go_on);
        }
    }

    fn picture(&self) -> Picture {
        Picture {
            image: self.colour.image().clone(),
            realism: self.channels.as_ref().map(ChannelMixes::maps),
        }
    }

    fn memory_size(&self) -> usize {
        let channels = self.channels.as_ref().map_or(0, |mixes| {
            [&mixes.roughness, &mixes.metal, &mixes.glow, &mixes.height]
                .iter()
                .map(|c| c.image().memory_size())
                .sum::<usize>()
                + mixes.surface.memory_size()
        });
        self.colour.image().memory_size() + channels
    }
}

/// The work of two mixes together: the tiles of the one with more, and
/// the layers of both.
fn both(a: MixWork, b: MixWork) -> MixWork {
    MixWork {
        tiles: a.tiles.max(b.tiles),
        layers: a.layers + b.layers,
    }
}

/// What a mix looks like.
#[derive(Debug, Clone)]
struct Picture {
    image: Image,
    realism: Option<RealismMaps>,
}

/// A texture set's mix, kept up to date.
#[derive(Debug, Default)]
struct Shown {
    /// The set as it is now.
    set: Option<Arc<TextureSet>>,
    /// The whole mix, unless it is away being brought up to date.
    whole: Option<Mix>,
    /// Its work on another thread, and the set it is brought up to.
    away: Option<(Arc<TextureSet>, Task<Mix>)>,
    /// Whether the whole mix is behind the set, and since when the set has
    /// been as it is.
    behind: Option<Instant>,
    /// The small copy shown meanwhile.
    small: Option<(small::SmallCopies, Mix)>,
    /// With its guide laid over: the picture, and the guides' revision it
    /// was made for.
    guided: Option<(u64, Image, Image)>,
}

/// Up to this many layers are laid on, all tiles together, before the
/// frame is drawn ([`Composite::work_to`]): some 40 ms on a slow computer.
const AT_ONCE: usize = 350;

/// How long a set must be left alone before its whole texture is mixed:
/// while a slider moves, only the small copy is.
const LEFT_ALONE: Duration = Duration::from_millis(120);

/// Every texture set's mix, made again only where its layers changed.
#[derive(Debug)]
pub(crate) struct Composites {
    sets: HashMap<String, Shown>,
    /// The most mixed at once ([`AT_ONCE`]). Tests of everything else mix
    /// it all.
    pub(crate) at_once: usize,
}

impl Default for Composites {
    fn default() -> Self {
        Self {
            sets: HashMap::new(),
            at_once: if cfg!(test) { usize::MAX } else { AT_ONCE },
        }
    }
}

impl Shown {
    /// Takes the whole mix back if its work is over, waiting `patience`.
    /// Whether it came back.
    fn take_back(&mut self, patience: Duration) -> bool {
        let Some(done) = self
            .away
            .as_ref()
            .and_then(|(_, task)| task.finished(patience))
        else {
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

    /// Brought up to `set` as far as is quick, and the rest shown small.
    fn update(&mut self, set: &Arc<TextureSet>, at_once: usize) {
        let new = self.set.as_ref().is_none_or(|s| !Arc::ptr_eq(s, set));
        if !new && self.away.is_none() && self.behind.is_none() {
            return;
        }
        self.set = Some(Arc::clone(set));
        if new && let Some((_, task)) = &self.away {
            // For another set now: it stops after a few tiles.
            task.watch().stop();
            self.take_back(Duration::from_millis(20));
        }
        if self.away.is_none() {
            let mut whole = match self.whole.take().or_else(|| Mix::empty(set.size)) {
                Some(whole) => whole,
                None => return,
            };
            // (One too small for a small copy is quick enough as it is.)
            if small::times_smaller(set.size).is_none() || whole.is_quick(set, at_once) {
                whole.update_while(set, &|| true);
                self.whole = Some(whole);
                self.behind = None;
                self.small = None;
                return;
            }
            self.whole = Some(whole);
        }
        if new || self.behind.is_none() {
            self.behind = Some(Instant::now());
            self.mix_small(set);
        }
    }

    /// Mixes the small copy of `set`, if it has one.
    fn mix_small(&mut self, set: &TextureSet) {
        let Some(times) = small::times_smaller(set.size) else {
            return;
        };
        let (mut copies, mix) = self.small.take().unzip();
        let copies = copies.get_or_insert_default();
        let Some(small) = copies.of(set, times) else {
            return;
        };
        let Some(mut mix) = mix.or_else(|| Mix::empty(small.size)) else {
            return;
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
        let (Some(mut whole), Some(set)) = (self.whole.take(), self.set.clone()) else {
            return;
        };
        let wanted = Arc::clone(&set);
        let task = Task::start(move || {
            whole.update_while(&set, &|| !mesh::watch::stopped());
            whole
        });
        self.away = Some((wanted, task));
    }

    /// What the views show now.
    fn picture(&self) -> Option<Picture> {
        match (&self.small, &self.whole) {
            (Some((_, small)), _) => Some(small.picture()),
            (None, Some(whole)) => Some(whole.picture()),
            (None, None) => None,
        }
    }

    /// `picture` with `guide` laid over: only the tiles that changed since
    /// last time, when the guide is the same.
    fn guided(&mut self, picture: &Image, guide: Option<&Guide>, revision: u64) -> Image {
        let guide = guide.and_then(|guide| {
            if guide.image.size() == picture.size() {
                return Some(guide.clone());
            }
            // The small copy's guide is as small.
            let times = guide.image.size() / picture.size().max(1);
            let (copies, _) = self.small.as_mut()?;
            (times >= 2 && guide.image.size() == picture.size() * times)
                .then(|| copies.image("guide", &guide.image, times))
                .flatten()
                .map(|image| Guide {
                    image,
                    ..guide.clone()
                })
        });
        let Some(guide) = guide else {
            self.guided = None;
            return picture.clone();
        };
        let kept = self
            .guided
            .take()
            .filter(|(r, base, _)| *r == revision && base.size() == picture.size());
        let mut out = kept
            .as_ref()
            .map_or_else(|| picture.clone(), |(.., image)| image.clone());
        for index in 0..picture.tile_count() {
            let same = kept
                .as_ref()
                .is_some_and(|(_, base, _)| same_tile(base.tile(index), picture.tile(index)));
            if !same {
                out.set_tile(index, guide_tile(picture, &guide, index));
            }
        }
        self.guided = Some((revision, picture.clone(), out.clone()));
        out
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
            .map(|shown| {
                let whole = shown.whole.as_ref().map_or(0, Mix::memory_size);
                let small = shown
                    .small
                    .as_ref()
                    .map_or(0, |(copies, mix)| copies.memory_size() + mix.memory_size());
                let guided = shown
                    .guided
                    .as_ref()
                    .map_or(0, |(.., image)| image.memory_size());
                (whole + small + guided) as u64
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
            .any(|s| s.away.is_some() || s.behind.is_some())
    }

    /// Each frame: takes in the whole textures mixed since, and starts
    /// those whose sets have been left alone. Whether there is something
    /// new to show ([`Self::update`]).
    pub(crate) fn collect(&mut self) -> bool {
        let mut any = false;
        for shown in self.sets.values_mut() {
            if shown.take_back(Duration::ZERO) {
                any = true;
            } else {
                shown.send_away();
            }
        }
        any
    }

    /// The mixed images of `paint`'s texture sets, updated from what they
    /// were, with `guides` laid over.
    pub(crate) fn update(&mut self, paint: &PaintStore, guides: &Guides) -> Vec<PaintedTexture> {
        self.sets
            .retain(|material, _| paint.set(material).is_some());
        let mut out = Vec::new();
        for (material, set) in paint.sets() {
            let shown = self.sets.entry(material.to_string()).or_default();
            shown.update(set, self.at_once);
            let Some(picture) = shown.picture() else {
                continue;
            };
            let guide = guides.by_material.get(material);
            out.push(PaintedTexture {
                key: texture_key(material),
                material: material.to_string(),
                image: shown.guided(&picture.image, guide, guides.revision),
                realism: picture.realism,
            });
        }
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
mod tests {
    use super::*;
    use paint::Layer;

    #[test]
    fn keys_are_steady_and_never_zero() {
        assert_eq!(texture_key("Wood"), texture_key("Wood"));
        assert_ne!(texture_key("Wood"), texture_key("Metal"));
        assert_ne!(texture_key(""), 0);
    }

    #[test]
    fn composites_follow_the_store_and_share_unchanged_tiles() {
        let mut image = Image::new(128).unwrap();
        image.set_pixel(0, 0, [255; 4]);
        let mut set = TextureSet::new(128).unwrap();
        set.layers.push(Layer::paint("Paint", image));
        let mut store = PaintStore::default();
        store.put("Wood", Some(Arc::new(set.clone())));
        let mut composites = Composites::default();
        let first = composites.update(&store, &Guides::default());
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].image.pixel(0, 0), [255; 4]);
        // A change to one tile: the other tiles are the same tiles.
        set.layers[0]
            .image_mut()
            .unwrap()
            .set_pixel(100, 100, [9; 4]);
        store.put("Wood", Some(Arc::new(set)));
        let second = composites.update(&store, &Guides::default());
        let (a, b) = (&first[0].image, &second[0].image);
        assert!(Arc::ptr_eq(a.tile(0).unwrap(), b.tile(0).unwrap()));
        assert_eq!(b.pixel(100, 100), [9; 4]);
        assert!(second[0].realism.is_none(), "no realism channels");
        // Taken away: gone.
        store.put("Wood", None);
        assert!(composites.update(&store, &Guides::default()).is_empty());
    }

    #[test]
    fn a_guide_is_laid_over_the_paint_and_follows_it() {
        let mut image = Image::new(128).unwrap();
        image.set_pixel(0, 0, [200, 200, 200, 255]);
        let mut set = TextureSet::new(128).unwrap();
        set.layers.push(Layer::paint("Paint", image));
        let mut store = PaintStore::default();
        store.put("Wood", Some(Arc::new(set.clone())));
        let mut dark = Image::new(128).unwrap();
        dark.set_pixel(0, 0, [100, 100, 100, 255]);
        dark.set_pixel(1, 0, [100, 100, 100, 255]);
        let mut guides = Guides {
            revision: 1,
            ..Guides::default()
        };
        guides.by_material.insert(
            "Wood".into(),
            Guide {
                image: dark,
                opacity: 1.0,
                blend: paint::Blend::Multiply,
            },
        );
        let mut composites = Composites::default();
        let shown = composites.update(&store, &guides);
        // Multiplied: 200 × 100 / 255.
        assert_eq!(shown[0].image.pixel(0, 0)[0], 78);
        // Unpainted under it: the guide itself, over the material.
        assert_eq!(shown[0].image.pixel(1, 0), [100, 100, 100, 255]);
        // Painting again: the guide stays over the new paint.
        set.layers[0]
            .image_mut()
            .unwrap()
            .set_pixel(0, 0, [255, 255, 255, 255]);
        store.put("Wood", Some(Arc::new(set)));
        let shown = composites.update(&store, &guides);
        assert_eq!(shown[0].image.pixel(0, 0)[0], 100);
        // No guide: the paint alone.
        let shown = composites.update(
            &store,
            &Guides {
                revision: 2,
                ..Guides::default()
            },
        );
        assert_eq!(shown[0].image.pixel(0, 0)[0], 255);
    }

    #[test]
    fn realism_channels_are_packed_over_their_standard_values() {
        let mut set = TextureSet::new(128).unwrap();
        set.realism = true;
        let mut metal = Image::new(128).unwrap();
        metal.set_pixel(3, 3, [255, 255, 255, 255]);
        let mut layer = Layer::paint("Steel", Image::new(128).unwrap());
        layer.channels.metal = Some(paint::ChannelPart::Paint(metal));
        set.layers.push(layer);
        let mut store = PaintStore::default();
        store.put("Steel", Some(Arc::new(set.clone())));
        let mut composites = Composites::default();
        let shown = composites.update(&store, &Guides::default());
        let maps = shown[0].realism.as_ref().unwrap();
        assert_eq!(maps.surface.pixel(3, 3), [204, 255, 128, 255]);
        assert_eq!(maps.surface.pixel(0, 0), [204, 0, 128, 255]);
        assert_eq!(maps.glow.pixel(0, 0)[3], 0);
        // A change to one tile: the others are shared.
        if let Some(paint::ChannelPart::Paint(image)) = &mut set.layers[0].channels.metal {
            image.set_pixel(100, 100, [128, 128, 128, 255]);
        }
        store.put("Steel", Some(Arc::new(set)));
        let again = composites.update(&store, &Guides::default());
        let after = again[0].realism.as_ref().unwrap();
        assert!(Arc::ptr_eq(
            maps.surface.tile(0).unwrap(),
            after.surface.tile(0).unwrap()
        ));
        assert_eq!(after.surface.pixel(100, 100)[1], 128);
    }

    /// A set of `count` layers, `size` pixels across, each with a picture
    /// all over in a colour of its own, half see-through.
    fn heavy(size: u32, count: u8) -> TextureSet {
        let mut set = TextureSet::new(size).unwrap();
        for i in 0..count {
            let mut image = Image::new(size).unwrap();
            for index in 0..image.tile_count() {
                let colour = [i * 30, (index % 200) as u8, 200 - i * 20, 128];
                let tile = colour.iter().copied().cycle().take(paint::TILE_BYTES);
                image.set_tile(index, Some(Arc::new(tile.collect())));
            }
            set.layers.push(Layer::paint("Paint", image));
        }
        set
    }

    /// Frames until the whole textures are mixed.
    fn settle(composites: &mut Composites, store: &PaintStore, guides: &Guides) -> Vec<u32> {
        let mut sizes = Vec::new();
        let start = Instant::now();
        while composites.busy() {
            assert!(start.elapsed().as_secs() < 120, "never mixed");
            std::thread::sleep(Duration::from_millis(2));
            if composites.collect() {
                let shown = composites.update(store, guides);
                sizes.push(shown[0].image.size());
            }
        }
        sizes
    }

    #[test]
    fn a_big_change_shows_small_at_once_and_exactly_soon_after() {
        let mut composites = Composites {
            at_once: AT_ONCE,
            ..Composites::default()
        };
        let mut set = heavy(2048, 6);
        set.realism = true;
        set.layers[1].channels.metal = Some(paint::ChannelPart::Fill([255, 255, 255, 200]));
        let mut store = PaintStore::default();
        let guides = Guides::default();
        let exact = |set: &TextureSet| Composite::of(set).unwrap().image().clone();
        store.put("Wood", Some(Arc::new(set.clone())));
        // Opened: small first, then whole.
        let shown = composites.update(&store, &guides);
        assert_eq!(shown[0].image.size(), 512);
        assert_eq!(shown[0].realism.as_ref().unwrap().surface.size(), 512);
        let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
        let small = shown[0].image.pixel(100, 100);
        assert!(near(small, exact(&set).pixel(400, 400)), "the same colours");
        assert_eq!(settle(&mut composites, &store, &guides), [2048]);
        // Dragged: each step shows small, whatever is under way.
        for step in 1..8u8 {
            set.layers[0].opacity = 1.0 - f32::from(step) * 0.1;
            store.put("Wood", Some(Arc::new(set.clone())));
            let shown = composites.update(&store, &guides);
            assert_eq!(shown[0].image.size(), 512);
            let small = shown[0].image.pixel(9, 500);
            assert!(near(small, exact(&set).pixel(36, 2000)), "step {step}");
            if step % 3 == 0 {
                std::thread::sleep(LEFT_ALONE);
            }
            composites.collect();
        }
        settle(&mut composites, &store, &guides);
        let shown = composites.update(&store, &guides);
        assert!(shown[0].image == exact(&set), "exactly, in the end");
        let maps = shown[0].realism.as_ref().unwrap();
        let mut afresh = Composites::default();
        let same = afresh.update(&store, &guides);
        assert!(*maps == *same[0].realism.as_ref().unwrap());
        // A stroke is mixed whole, at once.
        let image = set.layers[2].image_mut().unwrap();
        image.set_pixel(7, 7, [1, 2, 3, 255]);
        store.put("Wood", Some(Arc::new(set.clone())));
        let shown = composites.update(&store, &guides);
        assert!(!composites.busy());
        assert!(shown[0].image == exact(&set));
    }

    #[test]
    fn a_guide_lies_over_the_small_copy_too() {
        let mut composites = Composites {
            at_once: 0,
            ..Composites::default()
        };
        let mut store = PaintStore::default();
        store.put("Wood", Some(Arc::new(heavy(1024, 1))));
        let mut dark = Image::new(1024).unwrap();
        for index in 0..dark.tile_count() {
            dark.set_tile(index, Some(Arc::new(vec![255; paint::TILE_BYTES])));
        }
        let mut guides = Guides {
            revision: 1,
            ..Guides::default()
        };
        let guide = Guide {
            image: dark,
            opacity: 1.0,
            blend: paint::Blend::Normal,
        };
        guides.by_material.insert("Wood".into(), guide);
        let shown = composites.update(&store, &guides);
        assert_eq!(shown[0].image.size(), 512);
        assert_eq!(shown[0].image.pixel(50, 50), [255; 4]);
        settle(&mut composites, &store, &guides);
        let shown = composites.update(&store, &guides);
        assert_eq!(shown[0].image.size(), 1024);
        assert_eq!(shown[0].image.pixel(50, 50), [255; 4]);
    }
}
