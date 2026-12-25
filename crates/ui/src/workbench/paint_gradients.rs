//! Making gradient layers ([decision 0194](../../../../docs/decisions/0194-gradient-fills.md)),
//! light and shade ([decision 0196](../../../../docs/decisions/0196-light-and-shade.md))
//! and smart masks ([decision 0195](../../../../docs/decisions/0195-smart-masks.md)):
//! these layers' pixels are made from their settings on the shapes
//! using their material. The Paint layers panel asks for it when one
//! is added or changed, and paint following the model when the shapes or
//! the texture size changed; the made pixels join that change's undo step.

use super::Workbench;
use crate::drawing::SceneDrawing;
use crate::text::tr;
use paint::{Content, Layer, TextureSet};

/// The status bar's note while made layers are being made.
const MAKING_NOTE: &str = crate::text!("Making the paint layers from their settings…");

impl Workbench {
    /// Makes the gradient layers of the materials asked for, each frame
    /// after the drawing is made.
    pub(super) fn make_gradients(&mut self, drawing: &SceneDrawing, ctx: &egui::Context) {
        // Not while a setting is dragged or typed: made again at every step
        // of a slider, a layer of light and shade (with its shadows) froze
        // the window for minutes. Once let go, it is made once.
        if self.paint_layers.is_dragging() || self.paint_layers.gradients_to_make.is_empty() {
            return;
        }
        // Making them can take a while on a big texture: say so first, and
        // make them the frame after, so the note shows while the window
        // waits rather than it just freezing.
        if !std::mem::replace(&mut self.paint_layers.making_announced, true) {
            self.note = Some(tr(MAKING_NOTE).to_string());
            ctx.request_repaint();
            return;
        }
        self.paint_layers.making_announced = false;
        let asked = std::mem::take(&mut self.paint_layers.gradients_to_make);
        for material in asked {
            let Some(set) = self.document.scene().paint().set(&material).cloned() else {
                continue;
            };
            let shapes = self.material_shapes(&material, drawing);
            let sources: Vec<bake::Source<'_>> = shapes
                .iter()
                .map(|(_, surface, slots)| bake::Source {
                    surface,
                    slots,
                    size: set.size,
                })
                .collect();
            let mut made = (*set).clone();
            let realism = made.realism;
            if !remake(&mut made.layers, &sources, realism) || made == *set {
                continue;
            }
            let command = scene::Command::SetTextureSet {
                material: material.clone(),
                set: Some(made),
            };
            if let Err(why) = self.document.execute_with_last(command) {
                self.note = Some(crate::trf!("Couldn't make the gradient: {}.", why));
            }
        }
        if self.note.as_deref() == Some(tr(MAKING_NOTE)) {
            self.note = None;
        }
    }
}

/// Makes `set`'s made layers again on `shapes`, if it has any.
pub(super) fn make_layers(
    set: &mut TextureSet,
    shapes: &[(u64, std::sync::Arc<paint::PaintSurface>, Vec<u32>)],
) {
    if !has_gradient(&set.layers) {
        return;
    }
    let sources: Vec<bake::Source<'_>> = shapes
        .iter()
        .map(|(_, surface, slots)| bake::Source {
            surface,
            slots,
            size: set.size,
        })
        .collect();
    let realism = set.realism;
    remake(&mut set.layers, &sources, realism);
}

/// Makes every gradient layer, light-and-shade layer (decision 0196),
/// material layer (decision 0210) and smart mask (decision 0195) in
/// `layers` (groups included) on `sources`. Whether there was one. With
/// `realism`, material layers get their roughness and metal too.
fn remake(layers: &mut [Layer], sources: &[bake::Source<'_>], realism: bool) -> bool {
    let mut any = false;
    for layer in layers {
        if let Some(mask) = &mut layer.mask
            && let Some(smart) = mask.smart
            && let Some(image) = bake::smart_mask(sources, &smart)
        {
            mask.image = image;
            any = true;
        }
        if let Some(lighting) = layer.lighting
            && let Some(image) = bake::lighting(sources, &lighting)
        {
            layer.content = Content::Paint(image);
            any = true;
        }
        if let Some(gradient) = layer.gradient
            && let Some(image) = bake::gradient(sources, &gradient)
        {
            layer.content = Content::Paint(image);
            any = true;
        }
        if let Some(fill) = layer.material
            && let Some(made) = bake::material(sources, &fill)
        {
            layer.content = Content::Paint(made.colour);
            let (roughness, metal) = if realism {
                (
                    Some(paint::ChannelPart::Paint(made.roughness)),
                    Some(paint::ChannelPart::Paint(made.metal)),
                )
            } else {
                (None, None)
            };
            layer.channels.roughness = roughness;
            layer.channels.metal = metal;
            any = true;
        }
        if let Content::Group(children) = &mut layer.content {
            any |= remake(children, sources, realism);
        }
    }
    any
}

fn has_gradient(layers: &[Layer]) -> bool {
    layers.iter().any(|l| {
        l.is_made()
            || l.mask.as_ref().is_some_and(|m| m.smart.is_some())
            || l.children().is_some_and(|c| has_gradient(c))
    })
}
