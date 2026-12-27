//! Which layers are seen, for the views and the brush ([decision 0341](../../../../../docs/decisions/0341-show-only-one-layer.md)):
//! one may be shown alone, and nothing is painted on a layer that is
//! hidden, by that or by its eye.

use super::super::Workbench;
use crate::attributes::PaintTool;
use crate::panel::Panel;
use crate::text::tr;
use paint::colour_change::Seen;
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

    /// Whether the brush lays its colour, rather than moving what is there.
    fn lays_colour(&self) -> bool {
        let brush = &self.attributes.brush;
        brush.tool == PaintTool::Fill || brush.brush.kind == paint::BrushKind::Paint
    }

    /// How the brush's colour, laid on `material` as things stand, is seen
    /// through the Colour changes over its layer ([decision 0348](../../../../../docs/decisions/0348-colour-change-layers.md));
    /// `None` when none changes it.
    pub(super) fn colour_seen(&self, material: &str, set: &TextureSet) -> Option<Seen> {
        let (target, on_mask) = self.painted_layer(material, set);
        // (Shown alone, a layer is seen without them.)
        if on_mask || !self.lays_colour() || self.layer_alone_of(material).is_some() {
            return None;
        }
        // A new layer goes over the chosen one.
        let path = target.or_else(|| self.paint_layers.active(material, set))?;
        let [r, g, b, _] = self.attributes.brush.brush.color;
        set.seen_through_changes(&path, [r, g, b])
    }

    /// Says, once, that a stroke begun on the layer at `path` of `material`
    /// won't look the colour chosen, and why: the brush lays the colour as
    /// it is, and a Colour change over it changes how it looks.
    pub(super) fn tell_colour_seen(&mut self, material: &str, set: &TextureSet, path: &[usize]) {
        let [r, g, b, _] = self.attributes.brush.brush.color;
        let alone = self.layer_alone_of(material).is_some();
        let seen = set
            .seen_through_changes(path, [r, g, b])
            .filter(|_| self.lays_colour() && !alone);
        // (A hardly different colour isn't worth a word.)
        let far = |s: &Seen| (0..3).any(|k| s.colour[k].abs_diff([r, g, b][k]) > 8);
        let told = seen.filter(far).map(|s| (material.to_string(), s.by));
        if told == self.brushing.told_seen {
            return;
        }
        if let Some((_, by)) = &told {
            self.note = Some(crate::trf!(
                "Your colour looks different here: {} changes the colours under it. The paint \
                 itself is the colour you chose.",
                by.join(", ")
            ));
        }
        self.brushing.told_seen = told;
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
