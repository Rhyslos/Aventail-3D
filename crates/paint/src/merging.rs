//! Merging a layer into the one under it ([decision 0181](../../../docs/decisions/0181-paint-layers.md),
//! [decision 0358](../../../docs/decisions/0358-merging-keeps-the-look.md)):
//! where one layer can show what the two did, nothing of the picture
//! changes. Whether it can is known from their settings in the common cases;
//! in the others the merge is made and looked at, and what will look
//! different is told, for the person to decide.

use crate::channel::{Channel, channel_view, uses};
use crate::image::{Image, TILE_BYTES};
use crate::set::{Layer, TextureSet};
use crate::{Blend, LayerPath};

/// Why a layer can't be merged into the one under it at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStop {
    /// There is no layer under it.
    NothingUnder,
    /// The one under it is a Colour change, which holds no paint.
    IntoAChange,
}

/// What looks different once a layer is merged into the one under it, where
/// one layer can't show what the two did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeChange {
    /// The one under it is hidden: both are then.
    Hidden,
    /// The one under it has this blend mode, and what was over it takes it
    /// on.
    TakesTheBlend(Blend),
    /// It loses its own blend mode where the one under it is see-through.
    LosesTheBlend(Blend),
    /// The one under it is clipped, and it is clipped with it.
    Clipped,
    /// It is a Colour change, and works on the one under it alone.
    ChangesLess,
    /// A layer clipped over them shows in other places, or more.
    ClippedOver,
}

/// A layer merged into the one under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// The set, with the one layer in place of the two.
    pub set: TextureSet,
    /// Where that is.
    pub path: LayerPath,
    /// What looks different, if anything does.
    pub changes: Option<MergeChange>,
}

/// The layer at a path and the one under it, with what lies round them.
struct Pair<'a> {
    upper: &'a Layer,
    lower: &'a Layer,
    /// The one over them.
    over: Option<&'a Layer>,
    /// Whether nothing lies under both.
    at_the_bottom: bool,
}

impl Pair<'_> {
    fn is_change(&self) -> bool {
        self.upper.colour_change().is_some()
    }

    fn clipped_over(&self) -> bool {
        self.over.is_some_and(|l| l.clipped)
    }

    /// Whether one layer surely shows what the two did, by their settings
    /// alone. (Over nothing a blend mode does nothing; and one layer over
    /// another comes to the same whatever lies under both, as do
    /// multiplying and screening twice, soft paint too.)
    fn surely_the_same(&self) -> bool {
        let (upper, lower) = (self.upper, self.lower);
        if !lower.visible || lower.clipped || self.clipped_over() {
            return false;
        }
        if self.is_change() {
            return upper.clipped || self.at_the_bottom;
        }
        let twice = matches!(lower.blend, Blend::Multiply | Blend::Screen);
        self.at_the_bottom || upper.blend == lower.blend && (twice || lower.blend == Blend::Normal)
    }

    /// What a merge that shows something else shows otherwise.
    fn change(&self) -> MergeChange {
        let (upper, lower) = (self.upper, self.lower);
        if !lower.visible {
            MergeChange::Hidden
        } else if self.is_change() && !upper.clipped {
            MergeChange::ChangesLess
        } else if lower.clipped && !upper.clipped {
            MergeChange::Clipped
        } else if lower.blend != Blend::Normal && upper.blend != lower.blend {
            MergeChange::TakesTheBlend(lower.blend)
        } else if self.clipped_over() || lower.clipped {
            MergeChange::ClippedOver
        } else {
            MergeChange::LosesTheBlend(upper.blend)
        }
    }
}

impl TextureSet {
    fn pair(&self, path: &[usize]) -> Option<Pair<'_>> {
        let (last, parent) = path.split_last()?;
        let list = match parent.is_empty() {
            true => &self.layers,
            false => self.layer(parent)?.children()?,
        };
        Some(Pair {
            upper: list.get(*last)?,
            lower: list.get(last.checked_sub(1)?)?,
            over: list.get(last + 1),
            at_the_bottom: *last == 1,
        })
    }

    /// Why the layer at `path` can't be merged into the one under it, if it
    /// can't. Quick: nothing is mixed (decision 0188).
    pub fn merge_stop(&self, path: &[usize]) -> Option<MergeStop> {
        match self.pair(path) {
            None => Some(MergeStop::NothingUnder),
            Some(pair) if pair.lower.colour_change().is_some() => Some(MergeStop::IntoAChange),
            Some(_) => None,
        }
    }

    /// The set with the layer at `path` mixed into the one under it (in its
    /// group) into one paint layer with the lower one's name, blend mode and
    /// clipping, and what then looks different, if anything. Strokes kept
    /// with either are dropped: the merged pixels can't be painted again
    /// stroke by stroke.
    pub fn merged(&self, path: &[usize]) -> Result<Merged, MergeStop> {
        if let Some(why) = self.merge_stop(path) {
            return Err(why);
        }
        let pair = self.pair(path).ok_or(MergeStop::NothingUnder)?;
        let mut set = self.clone();
        let path = set.mix_down(path).ok_or(MergeStop::NothingUnder)?;
        let same = pair.surely_the_same() || looks_like(self, &set);
        let changes = (!same).then(|| pair.change());
        Ok(Merged { set, path, changes })
    }

    /// Merges the layer at `path` into the one under it ([`Self::merged`])
    /// if that changes nothing of the picture. Returns its path.
    pub fn merge_down(&mut self, path: &[usize]) -> Option<LayerPath> {
        let merged = self.merged(path).ok().filter(|m| m.changes.is_none())?;
        *self = merged.set;
        Some(merged.path)
    }

    /// Mixes the layer at `path` into the one under it, whatever that does.
    fn mix_down(&mut self, path: &[usize]) -> Option<LayerPath> {
        let size = self.size;
        let (list, index) = self.siblings_mut(path)?;
        let below = index.checked_sub(1)?;
        let upper = &list[index];
        let lower = &list[below];
        // The lower layer mixed on its own, as Normal: what it shows. (Were
        // it hidden, its paint would be lost.)
        let mut base = lower.clone();
        (base.blend, base.visible) = (Blend::Normal, true);
        let mut top = upper.clone();
        // Both clipped to one under them: neither is to the other.
        top.clipped = upper.clipped && !lower.clipped;
        base.clipped = false;
        let pair = [base, top];
        let image = crate::composite::flatten(&pair, size)?;
        let mut merged = Layer::paint(lower.name.clone(), image);
        // Each realism channel either changes, mixed the same way
        // (decision 0207).
        for channel in Channel::ALL {
            if !uses(&pair, channel) {
                continue;
            }
            let both = TextureSet {
                size,
                layers: pair.to_vec(),
                realism: true,
                glow_strength: 1.0,
                repeats: false,
            };
            let view = channel_view(&both, channel);
            let image = crate::composite::flatten(&view.layers, size)?;
            *merged.channels.get_mut(channel) = Some(crate::ChannelPart::Paint(image));
        }
        merged.blend = lower.blend;
        merged.clipped = lower.clipped;
        merged.visible = lower.visible;
        merged.locked = lower.locked;
        list.remove(index);
        list[below] = merged;
        let mut out = path.to_vec();
        *out.last_mut()? = below;
        Some(out)
    }
}

/// How far apart, of 255, a texel of two pictures may be and look the same.
const LOOKS_THE_SAME: i32 = 5;

/// Whether two sets, `size` texels across, show the same picture, in colour
/// and in every channel, give or take what rounding does.
fn looks_like(a: &TextureSet, b: &TextureSet) -> bool {
    let same = |a: &[Layer], b: &[Layer], size: u32| {
        let mixed = [a, b].map(|layers| crate::composite::flatten(layers, size));
        matches!(mixed, [Some(a), Some(b)] if same_picture(&a, &b))
    };
    same(&a.layers, &b.layers, a.size)
        && Channel::ALL
            .into_iter()
            .filter(|c| [a, b].iter().any(|set| uses(&set.layers, *c)))
            .all(|c| {
                let [a, b] = [a, b].map(|set| channel_view(set, c));
                same(&a.layers, &b.layers, a.size)
            })
}

/// Whether two pictures of one size look the same: a colour counts by how
/// much of it is there.
fn same_picture(a: &Image, b: &Image) -> bool {
    let count = a.tile_count();
    let empty = [0u8; TILE_BYTES];
    let same_tile = |index: usize| {
        let (a, b) = (a.tile(index), b.tile(index));
        if let (Some(a), Some(b)) = (a, b)
            && std::sync::Arc::ptr_eq(a, b)
        {
            return true;
        }
        let of = |t: Option<&'_ crate::Tile>| t.map_or(empty.to_vec(), |t| t.to_vec());
        of(a)
            .chunks_exact(4)
            .zip(of(b).chunks_exact(4))
            .all(|(p, q)| {
                let (a, b) = (i32::from(p[3]), i32::from(q[3]));
                let laid = |c: u8, a: i32| i32::from(c) * a / 255;
                p == q
                    || (a - b).abs() <= LOOKS_THE_SAME
                        && (0..3).all(|c| (laid(p[c], a) - laid(q[c], b)).abs() <= LOOKS_THE_SAME)
            })
    };
    count == b.tile_count()
        && mesh::parallel::in_parallel_from(count, TILES_A_THREAD, |mut range| range.all(same_tile))
            .into_iter()
            .all(|same| same)
}

/// How many tiles are compared on a thread at least.
const TILES_A_THREAD: usize = 64;

#[cfg(test)]
mod tests;
