//! A texture set mixed and laid out for the views: its layers, a baked
//! map laid over them as a guide, and all of it over the material's own
//! colour, as the export writes it
//! ([decision 0334](../../../../docs/decisions/0334-paint-has-one-colour-everywhere.md)).

use super::{Guide, RealismMaps, guide_tile, same_tile, uses_realism};
use paint::laid::{Base, Laid, Paint};
use paint::{Channel, Composite, Coverage, Image, MixWork, TextureSet};
use std::sync::Arc;

/// What a mix is to show.
#[derive(Debug, Clone)]
pub(super) struct Wanted {
    pub(super) set: Arc<TextureSet>,
    /// Its guide, and the guides' revision.
    pub(super) guide: Option<(u64, Guide)>,
    /// The colours of the materials it lies on.
    pub(super) colours: Vec<[f32; 3]>,
    /// The texels its shapes' UV pieces cover, if known yet.
    pub(super) cover: Option<Arc<Coverage>>,
}

impl Wanted {
    /// Whether both ask for the same.
    pub(super) fn is(&self, other: &Self) -> bool {
        let same_cover = match (&self.cover, &other.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let revision = |w: &Self| w.guide.as_ref().map(|(r, _)| *r);
        same_cover
            && Arc::ptr_eq(&self.set, &other.set)
            && revision(self) == revision(other)
            && self.colours == other.colours
    }
}

/// The mix with its guide laid over.
#[derive(Debug)]
struct Guided {
    revision: u64,
    base: Image,
    image: Image,
}

/// A texture set's layers mixed: its colour, and its realism channels
/// while it uses them.
#[derive(Debug)]
pub(super) struct Mix {
    colour: Composite,
    guided: Option<Guided>,
    /// The colour over each of the materials' own.
    laid: Vec<Laid>,
    channels: Option<ChannelMixes>,
}

/// How soon a mix can be brought up to date ([`Mix::how_soon`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Soon {
    AtOnce,
    InParts,
    Later,
}

/// About how many layers are mixed in a tile in the time it takes to lay
/// one over a colour and hand it to the graphics card.
const LAYERS_A_LAID: usize = 4;

impl Mix {
    pub(super) fn empty(size: u32) -> Option<Self> {
        Some(Self {
            colour: Composite::empty(size)?,
            guided: None,
            laid: Vec::new(),
            channels: None,
        })
    }

    /// About how much there is to do to bring it up to `wanted`.
    fn work_to(&self, wanted: &Wanted) -> MixWork {
        let set = &wanted.set;
        let mut work = self.colour.work_to(set);
        let revision = |g: &Guided| g.revision;
        let new_guide =
            self.guided.as_ref().map(revision) != wanted.guide.as_ref().map(|(r, _)| *r);
        let tiles = set.size.div_ceil(paint::TILE).pow(2) as usize;
        let made = if new_guide { tiles } else { work.tiles };
        for (i, colour) in wanted.colours.iter().enumerate() {
            let base = Base::of(*colour);
            let paint = Paint::Colour(self.colour.image(), &base);
            let laid = self.laid.get(i).map_or(tiles, |laid| {
                laid.work_to(paint, wanted.cover.as_ref(), made)
            });
            work.tiles = work.tiles.max(laid.min(tiles));
            work.layers += laid * LAYERS_A_LAID;
        }
        if uses_realism(set) {
            let empty;
            let mixes = match &self.channels {
                Some(mixes) => Some(mixes),
                None => {
                    empty = ChannelMixes::empty(set.size);
                    empty.as_ref()
                }
            };
            if let Some(mixes) = mixes {
                let channels = mixes.work_to(set, wanted.cover.as_ref());
                work.tiles = work.tiles.max(channels.tiles);
                work.layers += channels.layers;
            }
        }
        work
    }

    /// How soon it can be brought up to `wanted`: at once with no more than
    /// `at_once` layers to lay on; a part each frame when, as for a
    /// stroke, it is on no more than half of the texture.
    pub(super) fn how_soon(&self, wanted: &Wanted, at_once: usize) -> Soon {
        let work = self.work_to(wanted);
        if work.layers <= at_once {
            Soon::AtOnce
        } else if work.tiles * 2 <= self.colour.image().tile_count() {
            Soon::InParts
        } else {
            Soon::Later
        }
    }

    /// Brought up to date with `wanted`, as long as `go_on` says so.
    pub(super) fn update_while(&mut self, wanted: &Wanted, go_on: &dyn Fn() -> bool) {
        let set = &wanted.set;
        self.colour.update_while(set, go_on);
        self.guide(wanted.guide.as_ref(), go_on);
        let cover = wanted.cover.as_ref();
        self.laid.truncate(wanted.colours.len());
        while self.laid.len() < wanted.colours.len()
            && let Some(laid) = Laid::empty(set.size)
        {
            self.laid.push(laid);
        }
        let mixed = self
            .guided
            .as_ref()
            .map_or(self.colour.image(), |g| &g.image);
        for (laid, colour) in self.laid.iter_mut().zip(&wanted.colours) {
            laid.update_while(Paint::Colour(mixed, &Base::of(*colour)), cover, go_on);
        }
        if !uses_realism(set) {
            self.channels = None;
            return;
        }
        if self.channels.is_none() {
            self.channels = ChannelMixes::empty(set.size);
        }
        if let Some(mixes) = &mut self.channels {
            mixes.update_while(set, cover, go_on);
        }
    }

    /// Lays `guide` over the mix: only the tiles that changed since last
    /// time, when the guide is the same.
    fn guide(&mut self, guide: Option<&(u64, Guide)>, go_on: &dyn Fn() -> bool) {
        let mix = self.colour.image();
        let Some((revision, guide)) = guide.filter(|(_, g)| g.image.size() == mix.size()) else {
            self.guided = None;
            return;
        };
        let kept = self
            .guided
            .take()
            .filter(|g| g.revision == *revision && g.base.size() == mix.size());
        let mut image = kept
            .as_ref()
            .map_or_else(|| mix.clone(), |g| g.image.clone());
        for index in 0..mix.tile_count() {
            let same = |g: &Guided| same_tile(g.base.tile(index), mix.tile(index));
            if kept.as_ref().is_some_and(same) {
                continue;
            }
            // Asked to stop: begun again next time.
            if !go_on() {
                return;
            }
            image.set_tile(index, guide_tile(mix, guide, index));
        }
        self.guided = Some(Guided {
            revision: *revision,
            base: mix.clone(),
            image,
        });
    }

    /// The colour over each of the materials' own, and the realism maps.
    pub(super) fn pictures(&self) -> (Vec<Image>, Option<RealismMaps>) {
        (
            self.laid.iter().map(|l| l.image().clone()).collect(),
            self.channels.as_ref().map(ChannelMixes::maps),
        )
    }

    pub(super) fn memory_size(&self) -> usize {
        let laid: usize = self.laid.iter().map(Laid::memory_size).sum();
        let guided = self.guided.as_ref().map_or(0, |g| g.image.memory_size());
        let channels = self.channels.as_ref().map_or(0, ChannelMixes::memory_size);
        let colour = self.colour.image().memory_size() + self.colour.memory_size();
        colour + laid + guided + channels
    }
}

/// The realism channels' mixes of one texture set.
#[derive(Debug)]
struct ChannelMixes {
    roughness: Composite,
    metal: Composite,
    glow: Composite,
    height: Composite,
    /// Roughness, metal and height over their standard values, in one.
    surface: Laid,
    /// The light given off.
    light: Laid,
}

impl ChannelMixes {
    /// Nothing mixed yet, for sets `size` pixels across.
    fn empty(size: u32) -> Option<Self> {
        Some(Self {
            roughness: Composite::empty(size)?,
            metal: Composite::empty(size)?,
            glow: Composite::empty(size)?,
            height: Composite::empty(size)?,
            surface: Laid::empty(size)?,
            light: Laid::empty(size)?,
        })
    }

    fn mixes(&self) -> [(Channel, &Composite); 4] {
        [
            (Channel::Roughness, &self.roughness),
            (Channel::Metal, &self.metal),
            (Channel::Glow, &self.glow),
            (Channel::Height, &self.height),
        ]
    }

    /// Roughness, metal and height, to be laid in one.
    fn surfaces(&self) -> Paint<'_> {
        let [rough, metal, height] =
            [&self.roughness, &self.metal, &self.height].map(Composite::image);
        Paint::Surface(rough, metal, height)
    }

    /// The glow, to be laid as light.
    fn lights(&self) -> Paint<'_> {
        Paint::Glow(self.glow.image())
    }

    /// About how much there is to mix to bring it up to `set`
    /// ([`Composite::work_to`]).
    fn work_to(&self, set: &TextureSet, cover: Option<&Arc<Coverage>>) -> MixWork {
        let mut all = MixWork::default();
        for (channel, mix) in self.mixes() {
            // (One no layer paints takes no work, and no room.)
            if mix.image().is_empty() && !paint::channel::uses(&set.layers, channel) {
                continue;
            }
            let work = mix.work_to(&paint::channel::channel_view(set, channel));
            all.tiles = all.tiles.max(work.tiles);
            all.layers += work.layers;
        }
        for (laid, paint) in [
            (&self.surface, self.surfaces()),
            (&self.light, self.lights()),
        ] {
            all.layers += laid.work_to(paint, cover, all.tiles) * LAYERS_A_LAID;
        }
        all
    }

    /// Brought up to date with `set`, as long as `go_on` says so.
    fn update_while(
        &mut self,
        set: &TextureSet,
        cover: Option<&Arc<Coverage>>,
        go_on: &dyn Fn() -> bool,
    ) {
        for (channel, mix) in [
            (Channel::Roughness, &mut self.roughness),
            (Channel::Metal, &mut self.metal),
            (Channel::Glow, &mut self.glow),
            (Channel::Height, &mut self.height),
        ] {
            let used = paint::channel::uses(&set.layers, channel);
            if !used && mix.image().is_empty() && mix.image().size() == set.size {
                continue;
            }
            mix.update_while(&paint::channel::channel_view(set, channel), go_on);
            if !used
                && mix.image().is_empty()
                && let Some(empty) = Composite::empty(set.size)
            {
                *mix = empty;
            }
        }
        let [rough, metal, height] =
            [&self.roughness, &self.metal, &self.height].map(Composite::image);
        self.surface
            .update_while(Paint::Surface(rough, metal, height), cover, go_on);
        self.light
            .update_while(Paint::Glow(self.glow.image()), cover, go_on);
    }

    fn maps(&self) -> RealismMaps {
        RealismMaps {
            surface: self.surface.image().clone(),
            glow: self.light.image().clone(),
        }
    }

    fn memory_size(&self) -> usize {
        let mixes = self
            .mixes()
            .map(|(_, mix)| mix.image().memory_size() + mix.memory_size());
        mixes.iter().sum::<usize>() + self.surface.memory_size() + self.light.memory_size()
    }
}
