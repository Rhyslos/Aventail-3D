//! The painted texture behind the UVs ([decision 0177](../../../../docs/decisions/0177-texture-painter-plan.md)):
//! while the viewport shows the Painted surface, the editor shows the
//! texture set of the material its first shape's first polygon uses, over
//! the material's own colour as the export writes it, updated tile by tile
//! as it changes.

use super::UvEditor;
use crate::attributes::channel_view::ChannelView;
use crate::background::{Task, waits};
use crate::paint_view::PaintedTexture;
use paint::{Image, TILE};
use scene::Document;
use std::sync::Arc;
use std::time::Duration;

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
pub(super) enum Show {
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

    /// A pixel (whose alpha only says whether a UV piece is there) as
    /// shown.
    fn pixel(self, p: [u8; 4]) -> egui::Color32 {
        match self {
            Self::Colour | Self::Glow => egui::Color32::from_rgb(p[0], p[1], p[2]),
            Self::Grey(c) => egui::Color32::from_gray(p[c]),
        }
    }

    /// `rgba` (`size` pixels) as shown.
    fn image(self, size: [usize; 2], rgba: &[u8]) -> egui::ColorImage {
        let pixels = rgba
            .chunks_exact(4)
            .map(|p| self.pixel([p[0], p[1], p[2], p[3]]))
            .collect();
        egui::ColorImage::new(size, pixels)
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

    /// The picture behind the UVs, as last given to egui.
    #[cfg(test)]
    pub(crate) fn painted_picture(&self) -> Option<&Image> {
        self.painted.as_ref().map(|p| &p.image)
    }

    /// Whether the painted texture is shown three by three (decision 0357).
    #[cfg(test)]
    pub(crate) fn shows_copies(&self) -> bool {
        self.tiling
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
        let (material, colour) = self.shown_material(doc)?;
        let mut of_it = textures.iter().filter(|t| t.material == material);
        let texture = of_it
            .clone()
            .find(|t| t.colour == colour)
            .or_else(|| of_it.next())?;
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
                    let pixels = if step == 1 {
                        tile_image(show, new.as_deref(), w, h)
                    } else {
                        reduced(show, image, (x, y, w, h), step)
                    };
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
            // Not waited for: the last picture will do.
            let done = self
                .painted_next
                .0
                .as_ref()
                .and_then(|(.., task)| task.finished(waits(Duration::ZERO)));
            let Some(done) = done else {
                ctx.request_repaint_after(Duration::from_millis(30));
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

    /// Whether the shown material's texture tiles (decision 0357).
    pub(super) fn shows_tiling(&self, doc: &Document) -> bool {
        let shown = self.shown_material(doc);
        let set = shown.and_then(|(material, _)| doc.scene().paint().set(&material));
        set.is_some_and(|set| set.repeats)
    }

    /// The name and colour of the material the first shown shape's first
    /// polygon uses.
    pub(crate) fn shown_material(&self, doc: &Document) -> Option<(String, [f32; 3])> {
        let scene = doc.scene();
        let id = *super::shown_objects(doc).first()?;
        let shape = scene.evaluated(id)?;
        let face = shape.mesh.faces().next()?.0;
        let slot = mesh::material::slot_of(&shape.mesh, face) as usize;
        let list = scene.material_list(id);
        list.get(slot)
            .or(list.first())
            .map(|m| (m.name.clone(), m.color))
    }
}

/// From this many pixels across a picture is made on another thread.
const BIG_PICTURE: u32 = 1024;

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
pub(super) fn whole(image: &Image, show: Show, step: u32) -> egui::ColorImage {
    let size = image.size();
    if step == 1 {
        show.image([size as usize; 2], &image.to_rgba())
    } else {
        reduced(show, image, (0, 0, size, size), step)
    }
}

/// The area `x`, `y`, `w` × `h` of `image` shown `step` times smaller:
/// each texel shown the average of the `step` × `step` it stands for, or
/// of those a UV piece covers.
fn reduced(
    show: Show,
    image: &paint::Image,
    (x, y, w, h): (u32, u32, u32, u32),
    step: u32,
) -> egui::ColorImage {
    let (cw, ch) = (w.div_ceil(step), h.div_ceil(step));
    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    let across = image.tiles_across();
    // For each texel shown in a row: of the texels covered, and of all.
    let mut sums = vec![[[0u32; 4]; 2]; cw as usize];
    for sy in 0..ch {
        sums.fill([[0; 4]; 2]);
        for py in (y + sy * step)..(y + (sy + 1) * step).min(y + h) {
            // A tile's stretch of the row at a time: this runs over a
            // stroke's tiles every frame.
            let mut px = x;
            while px < x + w {
                let end = ((px / TILE + 1) * TILE).min(x + w);
                let tile = image.tile((py / TILE * across + px / TILE) as usize);
                let from = ((py % TILE * TILE + px % TILE) * 4) as usize;
                let row = tile.and_then(|t| t.get(from..from + ((end - px) * 4) as usize));
                let into = &mut sums[((px - x) / step) as usize..];
                for (n, sums) in into
                    .iter_mut()
                    .take((end - px).div_ceil(step) as usize)
                    .enumerate()
                {
                    let Some(row) = row else {
                        sums[1][3] += step.min(end - px - n as u32 * step);
                        continue;
                    };
                    let at = n * step as usize * 4;
                    let part = &row[at..(at + step as usize * 4).min(row.len())];
                    for p in part.chunks_exact(4) {
                        for sum in &mut sums[usize::from(p[3] == 0)..] {
                            for c in 0..3 {
                                sum[c] += u32::from(p[c]);
                            }
                            sum[3] += 1;
                        }
                    }
                }
                px = end;
            }
        }
        for sums in &sums {
            let [r, g, b, n] = if sums[0][3] > 0 { sums[0] } else { sums[1] };
            let n = n.max(1);
            rgba.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]);
        }
    }
    show.image([cw as usize, ch as usize], &rgba)
}

/// A tile's `w` × `h` pixels (rows of [`paint::TILE`] pixels) as an egui
/// image.
fn tile_image(show: Show, tile: Option<&Vec<u8>>, w: u32, h: u32) -> egui::ColorImage {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    if let Some(tile) = tile {
        for row in 0..h as usize {
            let from = row * paint::TILE as usize * 4;
            let to = row * w as usize * 4;
            rgba[to..to + w as usize * 4].copy_from_slice(&tile[from..from + w as usize * 4]);
        }
    }
    show.image([w as usize, h as usize], &rgba)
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
        let rgb = egui::Color32::from_rgb;
        assert_eq!(Show::Grey(1).pixel([10, 200, 30, 255]), rgb(200, 200, 200));
        // Whether a UV piece is there or not, nothing is see-through.
        assert_eq!(Show::Glow.pixel([255, 128, 0, 0]), rgb(255, 128, 0));
        assert_eq!(Show::Colour.pixel([1, 2, 3, 0]), rgb(1, 2, 3));
    }

    #[test]
    fn a_picture_shown_smaller_averages_what_the_pieces_cover() {
        let mut image = Image::new(64).unwrap();
        image.set_pixel(0, 0, [100, 0, 0, 255]);
        image.set_pixel(1, 0, [200, 0, 0, 255]);
        image.set_pixel(0, 1, [9, 9, 9, 0]);
        for (x, y) in [(2, 0), (3, 0), (2, 1), (3, 1)] {
            image.set_pixel(x, y, [40, 40, 40, 0]);
        }
        let small = reduced(Show::Colour, &image, (0, 0, 64, 64), 2);
        assert_eq!(small.size, [32, 32]);
        assert_eq!(small.pixels[0], egui::Color32::from_rgb(150, 0, 0));
        assert_eq!(small.pixels[1], egui::Color32::from_rgb(40, 40, 40));
    }

    #[test]
    fn a_smaller_picture_is_the_same_whole_or_tile_by_tile() {
        // Of a size that ends inside its last tiles, one tile bare.
        let mut image = Image::new(200).unwrap();
        for i in 0..200u32 * 200 {
            let (x, y) = (i % 200, i / 200);
            if x / 64 != 1 || y / 64 != 1 {
                let k = i.wrapping_mul(2_654_435_761) >> 8;
                let p = [k as u8, (k >> 8) as u8, (k >> 4) as u8, (k % 3 * 100) as u8];
                image.set_pixel(x, y, p);
            }
        }
        for step in [2, 4, 32] {
            let whole = whole(&image, Show::Colour, step);
            for index in 0..image.tile_count() {
                let (x, y, w, h) = image.tile_area(index);
                let part = reduced(Show::Colour, &image, (x, y, w, h), step);
                for (i, p) in part.pixels.iter().enumerate() {
                    let (px, py) = (i % part.size[0], i / part.size[0]);
                    let at = (y / step) as usize + py;
                    let at = at * whole.size[0] + (x / step) as usize + px;
                    assert_eq!(whole.pixels[at], *p);
                }
            }
            // And as adding up one texel at a time gives it.
            let (mut covered, mut all) = ([0u32; 2], [0u32; 2]);
            for (x, y) in (0..step).flat_map(|y| (0..step).map(move |x| (x, y))) {
                let p = image.pixel(66 - 66 % step + x, y);
                all = [all[0] + u32::from(p[0]), all[1] + 1];
                if p[3] > 0 {
                    covered = [covered[0] + u32::from(p[0]), covered[1] + 1];
                }
            }
            let [sum, n] = if covered[1] > 0 { covered } else { all };
            assert_eq!(whole.pixels[(66 / step) as usize].r(), (sum / n) as u8);
        }
    }
}
