//! How the painted textures lie on the shapes drawn ([decision 0334](../../../../docs/decisions/0334-paint-has-one-colour-everywhere.md)):
//! which colours each is laid over, and which texels its shapes cover.

use crate::paint_view::covers::{Covers, Slots};
use crate::paint_view::{OnShapes, laid_key};
use mesh::Mesh;
use paint::PaintStore;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The painted materials met while the shapes are gone through.
#[derive(Debug, Default)]
pub(super) struct Painted {
    met: HashMap<String, Met>,
}

/// A painted material: its colours, and the shapes that show it.
#[derive(Debug, Default)]
struct Met {
    colours: Vec<[f32; 3]>,
    shapes: Vec<Slots>,
    /// Those shapes, each once however many objects share it.
    once: HashSet<(*const Mesh, Vec<u32>)>,
}

impl Painted {
    /// The key of each of `materials`' textures, laid over that material's
    /// colour; 0 for one without paint.
    pub(super) fn textures(
        &mut self,
        paint: &PaintStore,
        materials: &[scene::Material],
    ) -> Vec<u64> {
        materials
            .iter()
            .map(|m| {
                if paint.set(&m.name).is_none() {
                    return 0;
                }
                let colours = &mut self.met.entry(m.name.clone()).or_default().colours;
                let n = colours.iter().position(|c| *c == m.color);
                laid_key(
                    &m.name,
                    n.unwrap_or_else(|| {
                        colours.push(m.color);
                        colours.len() - 1
                    }),
                )
            })
            .collect()
    }

    /// Notes that `shape` shows `materials`.
    pub(super) fn lies_on(&mut self, materials: &[scene::Material], shape: &Arc<Mesh>) {
        for (name, met) in &mut self.met {
            let slots: Vec<u32> = (0u32..)
                .zip(materials)
                .filter(|(_, m)| m.name == *name)
                .map(|(slot, _)| slot)
                .collect();
            let mut first = || met.once.insert((Arc::as_ptr(shape), slots.clone()));
            if !slots.is_empty() && first() {
                met.shapes.push((Arc::clone(shape), slots));
            }
        }
    }

    /// How each painted material's texture lies on its shapes, `covers`
    /// kept from last time where they still do.
    pub(super) fn on_shapes(
        self,
        paint: &PaintStore,
        covers: &mut Covers,
    ) -> HashMap<String, OnShapes> {
        covers.keep_only(|material| self.met.contains_key(material));
        self.met
            .into_iter()
            .filter_map(|(material, met)| {
                let size = paint.set(&material)?.size;
                let cover = covers.of(&material, size, met.shapes);
                let colours = met.colours;
                Some((material, OnShapes { colours, cover }))
            })
            .collect()
    }
}
