//! Which layers are seen, for the views and the brush ([decision 0341](../../../../../docs/decisions/0341-show-only-one-layer.md)):
//! one may be shown alone, and nothing is painted on a layer that is
//! hidden, by that or by its eye.

use super::super::Workbench;
use crate::panel::Panel;
use crate::text::tr;
use paint::{LayerPath, TextureSet};

impl Workbench {
    /// Tells the views which layer is shown alone. Only while the Paint
    /// layers panel is there to say so: without it, all are shown.
    pub(in crate::workbench) fn show_layer_alone(&mut self) {
        self.paint_layers.follow_alone(&self.document);
        let said = self.dock.find_tab(&Panel::PaintLayers).is_some();
        let alone = self.paint_layers.alone().filter(|_| said);
        let layer = alone.map(|a| (a.material.clone(), a.path.clone()));
        self.bakes.guides.show_only(layer);
    }

    /// The layer of `material` shown alone, if one is.
    pub(super) fn layer_alone_of(&self, material: &str) -> Option<LayerPath> {
        // (As the panel has it: a stroke may just have given the shape a
        // material of its own.)
        self.bakes.guides.only.as_ref()?;
        let alone = self.paint_layers.alone()?;
        (alone.material == material).then(|| alone.path.clone())
    }

    /// Why a stroke on `material` wouldn't be seen, and so isn't painted:
    /// the layer it would go on (`path`, or a new one over it when
    /// `makes_new`) is hidden.
    pub(super) fn hidden_from_the_brush(
        &self,
        material: &str,
        set: &TextureSet,
        path: Option<&[usize]>,
        makes_new: bool,
    ) -> Option<String> {
        // What has to be seen: the layer, or the group a new one goes in.
        let seen = match path {
            Some(path) if makes_new => &path[..path.len().saturating_sub(1)],
            Some(path) => path,
            None => &[],
        };
        let name = |path: &[usize]| set.layer(path).map(|l| l.name.clone()).unwrap_or_default();
        // What shows alone hides everything outside it, and shows what is
        // hidden round it.
        let mut from = 1;
        if let Some(alone) = self.layer_alone_of(material) {
            let inside = seen.starts_with(&alone);
            if !inside {
                return Some(if makes_new {
                    crate::trf!(
                        "Nothing painted: it would need a new layer, hidden while only {} is \
                         shown. Show all, in Paint layers, brings the others back.",
                        name(&alone)
                    )
                } else {
                    crate::trf!(
                        "Nothing painted: {} is hidden while only {} is shown. Show all, in \
                         Paint layers, brings it back.",
                        name(seen),
                        name(&alone)
                    )
                });
            }
            from = alone.len() + 1;
        }
        let hidden = (from..=seen.len())
            .map(|n| &seen[..n])
            .find(|path| set.layer(path).is_some_and(|l| !l.visible))?;
        Some(if hidden.len() < seen.len() || makes_new {
            crate::trf!(
                "Nothing painted: the group {} is hidden. Click its eye in Paint layers to show \
                 it.",
                name(hidden)
            )
        } else {
            crate::trf!(
                "Nothing painted: {} is hidden. Click its eye in Paint layers to show it.",
                name(hidden)
            )
        })
    }
}

/// What the eraser says on a layer whose see-through part is locked.
pub(super) fn nothing_to_erase(layer: &str) -> String {
    crate::trf!(
        "Nothing erased: the see-through part of {} is locked. Untick Lock see-through part, in \
         Paint layers, to erase.",
        layer
    )
}

/// What a stroke that found no paint on such a layer says.
pub(super) fn nothing_painted_there() -> &'static str {
    tr(
        "Nothing changed: this layer has no paint there, and its see-through part is locked. \
         Untick Lock see-through part, in Paint layers, to paint past its edges.",
    )
}
