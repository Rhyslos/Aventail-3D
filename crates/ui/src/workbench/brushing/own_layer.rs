//! A stroke changes its own layer and nothing else ([decision 0335](../../../../../docs/decisions/0335-paint-is-never-lost.md)):
//! what it paints is put into the texture set as that is now, each time.
//! While the stroke goes on, other layers may change under it: a layer of
//! light and shade is finished, a graph fill follows its graph.

use super::BrushSession;
use crate::text::tr;
use paint::{Image, Layer, LayerPath, StrokeRecord, TextureSet};
use std::sync::Arc;

/// The layer a stroke paints on.
#[derive(Debug, Clone)]
pub(super) struct OwnLayer {
    /// Where it is among the set's layers.
    path: LayerPath,
    /// Whether it paints the layer's mask (decision 0182).
    pub(super) on_mask: bool,
    /// What the stroke last left there: how the layer is known again.
    left: Image,
    /// The layer the stroke makes to paint on, not in the project yet, and
    /// the one it goes above.
    new: Option<Option<LayerPath>>,
}

/// The picture a stroke paints on `layer`: its own, or its mask's.
fn painted_on(layer: &Layer, mask: bool) -> Option<Image> {
    if mask {
        layer.mask.as_ref().map(paint::Mask::painting)
    } else {
        layer.image().cloned()
    }
}

impl OwnLayer {
    /// The layer at `path`, holding `image` now; `new` if the stroke makes
    /// it, above the layer given.
    pub(super) fn at(
        path: LayerPath,
        on_mask: bool,
        image: Image,
        new: Option<Option<LayerPath>>,
    ) -> Self {
        Self {
            path,
            on_mask,
            left: image,
            new,
        }
    }

    /// Where the layer was when last looked for.
    pub(super) fn path(&self) -> &LayerPath {
        &self.path
    }

    /// Where the layer is in `set`, as it is now: where it was, or where
    /// it went. `None` when it is gone.
    fn find(&self, set: &TextureSet) -> Option<LayerPath> {
        let is_it = |layer: &Layer| painted_on(layer, self.on_mask).as_ref() == Some(&self.left);
        if set.layer(&self.path).is_some_and(is_it) {
            return Some(self.path.clone());
        }
        set.listed(true)
            .into_iter()
            .map(|(path, _)| path)
            .find(|path| set.layer(path).is_some_and(is_it))
    }
}

impl BrushSession {
    /// The texture set as it is `now` (`None` without one), with what this
    /// stroke has painted on its layer, and its record too when `ended`.
    /// `None` when the layer is gone, or the texture has another size.
    pub(super) fn painted_into(
        &mut self,
        now: Option<&Arc<TextureSet>>,
        ended: bool,
    ) -> Option<TextureSet> {
        let size = self.canvases.colour.image().size();
        let mut set = match now {
            Some(set) => (**set).clone(),
            None if self.own.new.is_some() => TextureSet::new(size)?,
            None => return None,
        };
        if set.size != size {
            return None;
        }
        self.own.path = match self.own.new.take() {
            Some(above) => set.add_paint_layer(tr("Paint"), above.as_deref())?,
            None => self.own.find(&set)?,
        };
        let layer = set.layer_mut(&self.own.path)?;
        self.own.left = self.canvases.colour.image().clone();
        match (&mut layer.mask, self.own.on_mask) {
            (Some(mask), true) => mask.set_painting(self.own.left.clone()),
            _ => {
                if let Some(image) = layer.image_mut() {
                    *image = self.own.left.clone();
                }
                for (channel, canvas, _) in &self.canvases.channels {
                    // (One it hasn't painted in, on a locked layer, isn't
                    // made for it.)
                    if !canvas.has_changed() && layer.channels.get(*channel).is_none() {
                        continue;
                    }
                    let painted = paint::ChannelPart::Paint(canvas.image().clone());
                    *layer.channels.get_mut(*channel) = Some(painted);
                }
            }
        }
        if ended {
            // The record joins the layer's strokes when the stroke ends:
            // copying it, as it grows with every dab, on every move made
            // long strokes slower and slower (a review found it).
            let strokes: &mut Vec<Arc<StrokeRecord>> = match (&mut layer.mask, self.own.on_mask) {
                (Some(mask), true) => &mut mask.strokes,
                _ => &mut layer.strokes,
            };
            strokes.extend(self.finished.iter().cloned().map(Arc::new));
            strokes.push(Arc::new(self.record.clone()));
        }
        Some(set)
    }
}
