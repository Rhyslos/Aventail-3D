//! Copying a layer to another material ([decision 0344](../../../../docs/decisions/0344-hidden-things-in-the-painter.md)).

use super::{PaintLayersPanel, put_set};
use paint::{Content, Layer, TextureSet};
use scene::Document;

/// `layer` as it can lie in another material's set: made layers are made
/// again on that material's shapes, and seams marked here are left out.
fn made_elsewhere(layer: &mut Layer) -> bool {
    if let Some(graph) = &mut layer.graph {
        graph.made = 0;
    }
    if let Some(blend) = &mut layer.seam_blend {
        blend.seams.clear();
        blend.made = 0;
    }
    // A decal lies on this material's object: there it is plain paint, at the
    // same places of the texture.
    layer.decal = None;
    let mut remake = layer.is_made() || layer.mask.as_ref().is_some_and(|m| m.smart.is_some());
    if let Content::Group(children) = &mut layer.content {
        for child in children {
            remake |= made_elsewhere(child);
        }
    }
    remake
}

/// `layer` of a texture `size` pixels across at `to` pixels.
fn at_size(layer: Layer, size: u32, to: u32) -> Option<Layer> {
    if size == to {
        return Some(layer);
    }
    let mut set = TextureSet::new(size)?;
    set.layers = vec![layer];
    paint::resize::resized(&set, to, &[])?.layers.pop()
}

impl PaintLayersPanel {
    /// Puts a copy of the layer at `path` of `material` on top of the
    /// layers of material `to`, as one undo step.
    pub(super) fn copy_layer(
        &mut self,
        doc: &mut Document,
        (material, path): (&str, &[usize]),
        to: &str,
        note: &mut Option<String>,
    ) {
        let paint = doc.scene().paint();
        let Some((from, mut layer)) = paint
            .set(material)
            .and_then(|set| Some((set.size, set.layer(path)?.clone())))
        else {
            return;
        };
        let there = paint.set(to).map(|set| (**set).clone());
        let there = there.or_else(|| TextureSet::new(doc.scene().texture().size));
        let Some(mut set) = there else {
            return;
        };
        let remake = made_elsewhere(&mut layer);
        // With nothing under it, a clipped layer would show nowhere.
        layer.clipped &= !set.layers.is_empty();
        let name = layer.name.clone();
        set.realism |= paint::channel::any_channels(std::slice::from_ref(&layer));
        let copied = at_size(layer, from, set.size).and_then(|layer| set.insert_layer(layer, None));
        let Some(top) = copied else {
            *note = Some(crate::trf!(
                "{} has as many layers as it can hold: merge or delete some first.",
                to
            ));
            return;
        };
        *note = None;
        let label = crate::text!("Copy a paint layer to another material");
        put_set(doc, to, set, (label, None), note);
        if note.is_some() {
            return;
        }
        // Chosen there, for when that material is shown.
        self.active.insert(to.to_string(), top);
        if remake && !self.gradients_to_make.iter().any(|m| m == to) {
            self.gradients_to_make.push(to.to_string());
        }
        *note = Some(crate::trf!(
            "{} is copied to {}, on top of its layers. {} is still the one shown here.",
            name,
            to,
            material
        ));
    }

    /// The material shown, its set (an empty one if it has none) and the
    /// chosen layer.
    pub(super) fn shown_set(
        &self,
        doc: &Document,
    ) -> Option<(String, TextureSet, Option<paint::LayerPath>)> {
        let material = self.material(doc)?;
        let set = (doc.scene().paint().set(&material))
            .map(|set| (**set).clone())
            .or_else(|| TextureSet::new(doc.scene().texture().size))?;
        let active = self
            .active(&material, &set)
            .or_else(|| set.listed(false).first().map(|(p, _)| p.clone()));
        Some((material, set, active))
    }

    /// Says that a picture was asked for, for the material shown.
    pub(crate) fn ask_for_picture(&mut self, doc: &Document) {
        self.picture_asked = self.material(doc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paint::Image;

    #[test]
    fn a_layer_from_a_texture_of_another_size_is_resized() {
        let mut image = Image::new(64).unwrap();
        for y in 0..32 {
            for x in 0..64 {
                image.set_pixel(x, y, [200, 10, 10, 255]);
            }
        }
        let layer = at_size(Layer::paint("Red", image), 64, 128).unwrap();
        let image = layer.image().unwrap();
        assert_eq!(image.size(), 128);
        assert_eq!(image.pixel(60, 20), [200, 10, 10, 255]);
        assert_eq!(image.pixel(60, 100)[3], 0);
    }

    #[test]
    fn a_decal_is_plain_paint_elsewhere() {
        let picture = paint::Picture::new(1, 1, vec![9, 9, 9, 255]).unwrap();
        let mut layer = Layer::paint("Crest", Image::new(64).unwrap());
        layer.decal = Some(paint::Decal {
            picture,
            object: 1,
            at: glam::Vec3::ZERO,
            normal: glam::Vec3::Z,
            across: glam::Vec3::X,
            half: glam::Vec2::ONE,
            scale: glam::Vec3::ONE,
            flat: false,
        });
        let mut group = Layer::group("Signs", vec![layer]);
        assert!(!made_elsewhere(&mut group));
        assert!(!group.children().unwrap()[0].is_made());
    }
}
