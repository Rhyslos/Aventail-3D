//! The painted texture behind the UVs ([decision 0177](../../../../docs/decisions/0177-texture-painter-plan.md)):
//! while the viewport shows the Painted surface, the editor shows the
//! texture set of the material its first shape's first polygon uses,
//! updated tile by tile as it changes.

use super::UvEditor;
use crate::attributes::channel_view::ChannelView;
use crate::background::Task;
use crate::paint_view::PaintedTexture;
use paint::Image;
use scene::Document;
use std::sync::Arc;

/// A painted texture as shown here: which one, the image last given to
/// egui, and egui's handle.
#[derive(Clone)]
pub(super) struct PaintedShown {
    key: u64,
    image: paint::Image,
    handle: egui::TextureHandle,
    /// Texels of the image per texel shown: more than 1 for a texture
    /// bigger than the graphics card takes in one piece (decision 0191).
    step: u32,
    /// Which channel it shows.
    show: Show,
}

/// What the editor shows of a texture set: its colours, one realism
/// channel as greys (from the packed roughness, metal and height), or
/// the glow on black: what the views show (decision 0213).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    Colour,
    Grey(usize),
    Glow,
}

impl Show {
    fn of(view: ChannelView, realism: bool) -> Self {
        match (view, realism) {
            (ChannelView::Roughness, true) => Self::Grey(0),
            (ChannelView::Metal, true) => Self::Grey(1),
            (ChannelView::Height, true) => Self::Grey(2),
            (ChannelView::Glow, true) => Self::Glow,
            _ => Self::Colour,
        }
    }

    /// One pixel (sRGBA, straight alpha) as shown.
    fn pixel(self, p: [u8; 4]) -> [u8; 4] {
        match self {
            Self::Colour => p,
            Self::Grey(c) => [p[c], p[c], p[c], 255],
            Self::Glow => {
                let a = u16::from(p[3]);
                let k = |v: u8| ((u16::from(v) * a + 127) / 255) as u8;
                [k(p[0]), k(p[1]), k(p[2]), 255]
            }
        }
    }

    fn image(self, mut image: egui::ColorImage) -> egui::ColorImage {
        if self != Self::Colour {
            for p in &mut image.pixels {
                let [r, g, b, a] = p.to_srgba_unmultiplied();
                let [r, g, b, a] = self.pixel([r, g, b, a]);
                *p = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
            }
        }
        image
    }
}

impl std::fmt::Debug for PaintedShown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaintedShown")
            .field("key", &self.key)
            .finish()
    }
}

impl UvEditor {
    /// Whether a painted texture is shown behind the UVs.
    #[cfg(test)]
    pub(crate) fn shows_painted(&self) -> bool {
        self.painted.is_some()
    }

    /// The texture set's image to show behind the UVs, from `textures`,
    /// sent to egui (only the tiles that changed since last time).
    pub(super) fn painted_texture(
        &mut self,
        ctx: &egui::Context,
        doc: &Document,
        textures: &[PaintedTexture],
        view: ChannelView,
    ) -> Option<egui::TextureId> {
        let material = self.shown_material(doc)?;
        let texture = textures.iter().find(|t| t.material == material)?;
        let show = Show::of(view, texture.realism.is_some());
        let image = match (show, &texture.realism) {
            (Show::Grey(_), Some(maps)) => &maps.surface,
            (Show::Glow, Some(maps)) => &maps.glow,
            _ => &texture.image,
        };
        // A texture bigger than the graphics card takes is shown smaller.
        let most = ctx.input(|i| i.max_texture_side).max(64) as u32;
        let mut step = 1;
        while image.size() / step > most && step < paint::TILE {
            step *= 2;
        }
        if let Some(shown) = &mut self.painted
            && shown.key == texture.key
            && shown.image.size() == image.size()
            && shown.step == step
            && shown.show == show
        {
            let mut changed = false;
            for (index, (old, new)) in shown.image.tiles().iter().zip(image.tiles()).enumerate() {
                let same = match (old, new) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                };
                if !same {
                    changed = true;
                    let (x, y, w, h) = image.tile_area(index);
                    let pixels = show.image(if step == 1 {
                        tile_image(new.as_deref(), w, h)
                    } else {
                        reduced(image, (x, y, w, h), step)
                    });
                    shown.handle.set_partial(
                        [(x / step) as usize, (y / step) as usize],
                        pixels,
                        egui::TextureOptions::LINEAR,
                    );
                }
            }
            // Kept only when something changed (no copy each frame).
            if changed {
                shown.image = image.clone();
            }
            return Some(shown.handle.id());
        }
        // Another size than shown (a big texture's exact mix in place of its
        // small copy, say): making the whole picture of a big one takes a
        // while, so it is made away from the interface thread and the one
        // shown stays meanwhile.
        let shown = self
            .painted
            .as_ref()
            .filter(|s| s.key == texture.key && s.show == show)
            .map(|s| s.handle.id());
        let next = Next {
            key: texture.key,
            show,
            step,
            size: image.size(),
        };
        if shown.is_some() && image.size() / step >= BIG_PICTURE {
            if !matches!(&self.painted_next.0, Some((n, ..)) if *n == next) {
                let of = image.clone();
                let task = Task::start(move || whole(&of, show, step));
                self.painted_next.0 = Some((next, image.clone(), task));
            }
            let done = self
                .painted_next
                .0
                .as_ref()
                .and_then(|(.., task)| task.finished(PATIENCE));
            let Some(done) = done else {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
                return shown;
            };
            // One that went wrong stays as it is, so it is tried again only
            // for another picture.
            let Ok(picture) = done else {
                return shown;
            };
            let (_, of, _) = self.painted_next.0.take()?;
            return Some(self.show_painted(ctx, next, of, picture));
        }
        self.painted_next.0 = None;
        let picture = whole(image, show, step);
        Some(self.show_painted(ctx, next, image.clone(), picture))
    }

    /// Shows `picture`, made from `image`, from now on.
    fn show_painted(
        &mut self,
        ctx: &egui::Context,
        next: Next,
        image: Image,
        picture: egui::ColorImage,
    ) -> egui::TextureId {
        let handle = ctx.load_texture("painted texture", picture, egui::TextureOptions::LINEAR);
        let id = handle.id();
        self.painted = Some(PaintedShown {
            key: next.key,
            image,
            handle,
            step: next.step,
            show: next.show,
        });
        id
    }

    /// The name of the material the first shown shape's first polygon
    /// uses.
    fn shown_material(&self, doc: &Document) -> Option<String> {
        let scene = doc.scene();
        let id = *super::shown_objects(doc).first()?;
        let shape = scene.evaluated(id)?;
        let face = shape.mesh.faces().next()?.0;
        let slot = mesh::material::slot_of(&shape.mesh, face) as usize;
        let list = scene.material_list(id);
        list.get(slot).or(list.first()).map(|m| m.name.clone())
    }
}

/// From this many pixels across a picture is made on another thread.
const BIG_PICTURE: u32 = 1024;

/// How long the window waits for one: not at all. Tests of everything else
/// wait for it.
const PATIENCE: std::time::Duration =
    std::time::Duration::from_secs(if cfg!(test) { 600 } else { 0 });

/// A picture being made: of which texture, shown how, `step` times smaller
/// than its `size`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Next {
    key: u64,
    show: Show,
    step: u32,
    size: u32,
}

/// A picture being made, if any, with the image it is of. A copy of the
/// editor (another tab's) starts without.
#[derive(Debug, Default)]
pub(super) struct NextPicture(Option<(Next, Image, Task<egui::ColorImage>)>);

impl Clone for NextPicture {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// The whole of `image` as egui takes it.
fn whole(image: &Image, show: Show, step: u32) -> egui::ColorImage {
    let size = image.size();
    show.image(if step == 1 {
        egui::ColorImage::from_rgba_unmultiplied([size as usize; 2], &image.to_rgba())
    } else {
        reduced(image, (0, 0, size, size), step)
    })
}

/// The area `x`, `y`, `w` × `h` of `image` shown `step` times smaller:
/// each texel shown the average of `step` × `step` (by coverage).
fn reduced(
    image: &paint::Image,
    (x, y, w, h): (u32, u32, u32, u32),
    step: u32,
) -> egui::ColorImage {
    let (cw, ch) = (w.div_ceil(step), h.div_ceil(step));
    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    for sy in 0..ch {
        for sx in 0..cw {
            let mut sum = [0u32; 4];
            let mut count = 0;
            for dy in 0..step {
                for dx in 0..step {
                    let (px, py) = (x + sx * step + dx, y + sy * step + dy);
                    if px >= x + w || py >= y + h {
                        continue;
                    }
                    let p = image.pixel(px, py);
                    let a = u32::from(p[3]);
                    for c in 0..3 {
                        sum[c] += u32::from(p[c]) * a;
                    }
                    sum[3] += a;
                    count += 1;
                }
            }
            let a = sum[3].max(1);
            rgba.extend_from_slice(&[
                (sum[0] / a) as u8,
                (sum[1] / a) as u8,
                (sum[2] / a) as u8,
                (sum[3] / count.max(1)) as u8,
            ]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([cw as usize, ch as usize], &rgba)
}

/// A tile's `w` × `h` pixels (rows of [`paint::TILE`] pixels) as an egui
/// image, transparent for a tile nobody painted.
fn tile_image(tile: Option<&Vec<u8>>, w: u32, h: u32) -> egui::ColorImage {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    if let Some(tile) = tile {
        for row in 0..h as usize {
            let from = row * paint::TILE as usize * 4;
            let to = row * w as usize * 4;
            rgba[to..to + w as usize * 4].copy_from_slice(&tile[from..from + w as usize * 4]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_show_as_the_views_show_them() {
        assert_eq!(Show::of(ChannelView::Roughness, true), Show::Grey(0));
        assert_eq!(Show::of(ChannelView::Height, true), Show::Grey(2));
        // Without realism channels there is only colour to show.
        assert_eq!(Show::of(ChannelView::Metal, false), Show::Colour);
        assert_eq!(Show::of(ChannelView::All, true), Show::Colour);
        assert_eq!(
            Show::Grey(1).pixel([10, 200, 30, 255]),
            [200, 200, 200, 255]
        );
        assert_eq!(Show::Glow.pixel([255, 128, 0, 0]), [0, 0, 0, 255]);
        assert_eq!(Show::Glow.pixel([255, 128, 0, 255]), [255, 128, 0, 255]);
        assert_eq!(Show::Colour.pixel([1, 2, 3, 4]), [1, 2, 3, 4]);
    }
}
