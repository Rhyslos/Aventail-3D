//! Picking the colour shown under the mouse (decision 0183).

use super::super::Workbench;
use super::uv_at;
use crate::drawing::SceneDrawing;
use glam::Vec2;
use paint::laid::Base;
use scene::ObjectId;
use std::sync::Arc;

impl Workbench {
    /// Takes the colour shown on the shape under `at` (points, in a view
    /// of `size` seen through `camera`) as the brush's. Whether there was
    /// one.
    pub(super) fn pick_on_model(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) -> bool {
        let Some(hit) = self.brush_hit(drawing, camera, size, at) else {
            return false;
        };
        let triangle = hit.surface.triangles()[hit.triangle];
        let local = hit.model.inverse().transform_point3(hit.world);
        let uv = uv_at(&triangle, local);
        self.take_colour(hit.id, triangle.slot, uv)
    }

    /// Takes the colour shown at `uv` in the UV Editor as the brush's.
    pub(super) fn pick_flat(&mut self, drawing: &SceneDrawing, uv: Vec2) -> bool {
        let Some((id, triangle, ..)) = self.flat_ground(drawing, uv) else {
            return false;
        };
        self.take_colour(id, triangle.slot, uv)
    }

    /// Takes the colour object `id`'s material in `slot` shows at `uv`:
    /// its painted layers over its own colour, as the views and the export
    /// lay them (decision 0334), averaged over 3 × 3 texels (decision
    /// 0183), leaving out those round the UV piece, which no surface shows.
    fn take_colour(&mut self, id: ObjectId, slot: u32, uv: Vec2) -> bool {
        let material = self.material_at(id, slot);
        let scene = self.document.scene();
        let list = scene.material_list(id);
        let own = list
            .get(slot as usize)
            .or(list.first())
            .map_or([0.5; 3], |m| m.color);
        let base = Base::of(own);
        let mut sum = [0u32; 3];
        let mut count = 0;
        // With one layer shown alone, that is what is seen.
        let only = self.layer_alone_of(&material);
        // For a colour a Colour change is to change, what lies under it: the
        // colour before it changes it (decision 0348).
        let under = (self.paint_layers.picks_under.as_ref())
            .filter(|(m, _)| self.brushing.picking_for_swatch && *m == material)
            .map(|(_, path)| path);
        let set = (scene.paint().set(&material)).and_then(|set| match (under, only) {
            (Some(path), _) => Some(Arc::new(paint::TextureSet {
                layers: set.below(path),
                ..**set
            })),
            (None, Some(at)) => set.only(&at).map(Arc::new),
            (None, None) => Some(Arc::clone(set)),
        });
        if let Some(set) = set.as_deref()
            && uv.is_finite()
        {
            let size = i64::from(set.size);
            // The texture repeats past the square.
            let place = |v: f32| (v.rem_euclid(1.0) * set.size as f32) as i64;
            let (x, y) = (place(uv.x), place(1.0 - uv.y));
            // (On one that tiles, all of it shows.)
            let cover = (self.drawing.cover(&material)).filter(|_| !self.tiles(&material));
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
                let shows = cover.is_none_or(|c| c.at(x + dx, y + dy));
                if !shows && (dx, dy) != (0, 0) {
                    continue;
                }
                let at = |v: i64| v.rem_euclid(size) as u32;
                let mixed = paint::composite::pixel_at(set, at(x + dx), at(y + dy));
                for (sum, c) in sum.iter_mut().zip(base.under(mixed)) {
                    *sum += u32::from(c);
                }
                count += 1;
            }
        }
        let colour: [u8; 3] = if count > 0 {
            sum.map(|v| ((v + count / 2) / count) as u8)
        } else {
            base.under([0; 4])
        };
        self.take_up_colour(colour, &material);
        true
    }

    /// Takes `colour`, picked from what is called `from`: the brush's from
    /// now on, or the layer's swatch's whose Pick was clicked.
    pub(in crate::workbench) fn take_up_colour(&mut self, colour: [u8; 3], from: &str) {
        if std::mem::take(&mut self.brushing.picking_for_swatch) {
            self.brushing.picked_for_swatch = Some(colour);
        } else {
            self.attributes.brush.brush.color = [colour[0], colour[1], colour[2], 255];
        }
        self.note = Some(crate::trf!(
            "Picked {} from {}.",
            paint::palette::hex(colour),
            from
        ));
    }
}
