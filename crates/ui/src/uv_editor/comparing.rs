//! Looking at a version of the unwrap beside the unwrap now
//! ([decision 0346](../../../../docs/decisions/0346-unwrap-history.md)):
//! side by side, or on top of each other with a slider that fades from one
//! to the other. Panning and zooming move both together. Pieces that moved
//! are outlined, and a piece clicked in one is lit in both.
//!
//! It is only for looking: no tool works in the editor meanwhile, and a
//! band across the bottom says so, with the button that ends it.
//!
//! What it shows is worked out away from the interface thread: which
//! pieces moved ([`Compared`]), and the two pictures of the painting.

use super::UvEditor;
use super::history::{STOP_LOOKING, colour_of};
use super::painted::{Show, whole};
use super::painting::{add_line, add_polygon};
use super::shape::{UvShape, inside};
use crate::background::Answer;
use crate::text::tr;
use crate::theme;
use egui::{Align2, Color32, ColorImage, FontId, Pos2, Rect, Response, Sense, Ui, pos2, vec2};
use glam::Vec2;
use mesh::Mesh;
use paint::kept::KeptPaint;
use scene::{Document, FaceId, Fit, KeptObject, ObjectId, UvVersion};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// How the two are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Way {
    /// Next to each other, or one above the other where that has more room.
    #[default]
    SideBySide,
    /// In one place.
    OnTop,
}

/// From this many polygons only pieces' borders are drawn: the lines inside
/// would fill the pieces anyway.
const INSIDE_LINES_UP_TO: usize = 30_000;

/// The largest picture of a painting shown, in pixels across.
const PICTURE_UP_TO: u32 = 4096;

/// One of the two, then or now, as it is drawn.
#[derive(Debug, Default)]
struct Side {
    shapes: Vec<SideShape>,
}

/// One object's unwrap.
#[derive(Debug)]
struct SideShape {
    id: ObjectId,
    shape: UvShape,
    /// The borders of its pieces: which piece, and the line.
    outlines: Vec<(usize, [Vec2; 2])>,
    /// Which of its pieces lie elsewhere in the other.
    moved: Vec<bool>,
}

/// A version beside the unwrap now.
#[derive(Debug, Default)]
pub(super) struct Compared {
    /// The version it is of.
    version: u64,
    then: Side,
    now: Side,
    pub(super) fit: Fit,
}

/// Something shared, the same only as itself: held on to, so that nothing
/// new can lie where it was and be taken for it.
#[derive(Debug)]
struct Itself<T>(Arc<T>);

impl<T> Clone for Itself<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Itself<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What [`Compared`] was worked out for: the version, and the shapes now.
type ShapesKey = (u64, Vec<(ObjectId, Option<Itself<Mesh>>)>);

/// What a picture is of: the painting, the shapes it is on, and the
/// material's colour.
type PictureKey = (Painting, ShapesKey, [u32; 3]);

/// A picture of a painting, shown until another is ready.
#[derive(Default)]
struct Picture {
    answer: Answer<PictureKey, Arc<ColorImage>>,
    handle: Option<(PictureKey, egui::TextureHandle)>,
}

impl Clone for Picture {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// The lines last drawn of a side, and what for.
type Drawn = Option<(DrawnFor, Arc<egui::Mesh>)>;

#[derive(Debug, Clone, PartialEq)]
struct DrawnFor {
    compared: Itself<Compared>,
    rect: Rect,
    centre: Vec2,
    zoom: f32,
    on_top: bool,
    painted: bool,
}

/// Looking at a version.
#[derive(Clone)]
pub(crate) struct Comparing {
    /// Which.
    pub(super) id: u64,
    pub(super) way: Way,
    /// On top of each other: 0 shows how it was, 1 how it is now.
    pub(super) now_shows: f32,
    /// The polygons of the piece clicked.
    lit: Option<(ObjectId, BTreeSet<FaceId>)>,
    compared: Answer<ShapesKey, Arc<Compared>>,
    then_picture: Picture,
    now_picture: Picture,
    drawn: [Drawn; 2],
}

impl std::fmt::Debug for Comparing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Comparing")
            .field("id", &self.id)
            .field("way", &self.way)
            .field("lit", &self.lit)
            .finish()
    }
}

impl Comparing {
    pub(super) fn of(id: u64) -> Self {
        Self {
            id,
            way: Way::default(),
            now_shows: 0.5,
            lit: None,
            compared: Answer::default(),
            then_picture: Picture::default(),
            now_picture: Picture::default(),
            drawn: [None, None],
        }
    }

    /// Looks at version `id` instead, the same way.
    pub(super) fn turn_to(&mut self, id: u64) {
        self.id = id;
        self.lit = None;
    }

    /// How the version fits the model now, once known.
    pub(super) fn fit(&self) -> Option<Fit> {
        self.compared.last().map(|c| c.fit)
    }

    pub(super) fn forget_pictures(&mut self) {
        self.then_picture = Picture::default();
        self.now_picture = Picture::default();
    }

    /// The polygons lit, for tests.
    #[cfg(test)]
    pub(crate) fn lit(&self) -> Option<&(ObjectId, BTreeSet<FaceId>)> {
        self.lit.as_ref()
    }

    /// How many pieces are outlined as moved, then and now, for tests.
    #[cfg(test)]
    pub(crate) fn moved(&self) -> Option<(usize, usize)> {
        let count = |side: &Side| {
            let moved = side.shapes.iter().flat_map(|s| &s.moved);
            moved.filter(|m| **m).count()
        };
        self.compared
            .last()
            .map(|c| (count(&c.then), count(&c.now)))
    }

    /// Whether both have a picture of their painting, for tests.
    #[cfg(test)]
    pub(crate) fn pictures(&self) -> (bool, bool) {
        (
            self.then_picture.handle.is_some(),
            self.now_picture.handle.is_some(),
        )
    }
}

/// Whether two UVs are the same place.
fn same(a: Vec2, b: Vec2) -> bool {
    a.distance(b) <= mesh::uvs::SAME_UV
}

impl SideShape {
    fn of(id: ObjectId, mesh: &Arc<Mesh>) -> Option<Self> {
        let shape = UvShape::of(Arc::clone(mesh))?;
        // The sides that border a piece, by the edge and where it lies.
        let bits = |uv: Vec2| [uv.x.to_bits(), uv.y.to_bits()];
        let borders: HashSet<_> = shape
            .edges
            .iter()
            .filter(|(_, _, border)| *border)
            .map(|(line, key, _)| (*key, line.map(bits)))
            .collect();
        let mut outlines = Vec::new();
        for (face, corners) in &shape.polygons {
            let Some(piece) = shape.island_of.get(face.get() as usize) else {
                continue;
            };
            for k in 0..corners.len() {
                let (a, ua) = corners[k];
                let (b, ub) = corners[(k + 1) % corners.len()];
                let line = if a < b { [ua, ub] } else { [ub, ua] };
                if borders.contains(&(scene::EdgeKey::new(a, b), line.map(bits))) {
                    outlines.push((*piece, line));
                }
            }
        }
        Some(Self {
            id,
            shape,
            outlines,
            moved: Vec::new(),
        })
    }

    /// Marks the pieces with a polygon that lies elsewhere in `other`, or
    /// isn't there.
    fn mark_moved(&mut self, other: Option<&Self>) {
        let there: HashMap<FaceId, &Vec<(scene::VertexId, Vec2)>> = other
            .iter()
            .flat_map(|o| o.shape.polygons.iter().map(|(f, corners)| (*f, corners)))
            .collect();
        self.moved = vec![false; self.shape.islands.len()];
        for (face, corners) in &self.shape.polygons {
            let stays = there.get(face).is_some_and(|other| {
                other.len() == corners.len()
                    && other
                        .iter()
                        .zip(corners)
                        .all(|((v, a), (w, b))| v == w && same(*a, *b))
            });
            let piece = self.shape.island_of.get(face.get() as usize);
            if !stays && let Some(moved) = piece.and_then(|p| self.moved.get_mut(*p)) {
                *moved = true;
            }
        }
    }
}

/// `objects` as they were beside how they are `now` (each in the same
/// place).
fn compare(objects: &[KeptObject], now: &[Option<Arc<Mesh>>]) -> Compared {
    let mut out = Compared::default();
    for (object, now) in objects.iter().zip(now) {
        let then = object.mesh_beside(now.as_deref());
        let mut then = then.and_then(|m| SideShape::of(object.id, &m));
        let fitting = now.as_deref().and_then(|now| object.fitting(now));
        let mut now = now.as_ref().and_then(|m| SideShape::of(object.id, m));
        if let Some((_, fit)) = fitting {
            out.fit.known += fit.known;
            out.fit.gone += fit.gone;
            out.fit.new += fit.new;
        } else {
            out.fit.objects_gone += 1;
        }
        if let Some(then) = &mut then {
            then.mark_moved(now.as_ref());
        }
        if let Some(now) = &mut now {
            now.mark_moved(then.as_ref());
        }
        out.then.shapes.extend(then);
        out.now.shapes.extend(now);
    }
    out
}

/// The painting of a side.
#[derive(Debug, Clone, PartialEq)]
enum Painting {
    Kept(Itself<KeptPaint>),
    Now(Itself<paint::TextureSet>),
}

/// `painting` as the shapes with it show it, over the material's colour,
/// no more than `most` pixels across.
fn picture(
    painting: &Painting,
    colour: [f32; 3],
    shapes: &[(Arc<Mesh>, Vec<u32>)],
    most: u32,
) -> Option<ColorImage> {
    let set = match painting {
        Painting::Kept(kept) => kept.0.whole()?,
        Painting::Now(set) => Arc::clone(&set.0),
    };
    let mut cover = paint::Coverage::new(set.size);
    for (mesh, slots) in shapes {
        let Some(uvs) = mesh::uvs::Uvs::of(mesh) else {
            continue;
        };
        for (face, list) in mesh.faces() {
            if !slots.contains(&mesh::material::slot_of(mesh, face)) {
                continue;
            }
            mesh::face_triangles(mesh, list, |t| {
                let corner = |k: usize| uvs.corner(mesh, face, k).unwrap_or_default();
                cover.add(t.map(corner));
            });
        }
    }
    let mix = paint::Composite::of(&set)?;
    let base = paint::laid::Base::of(colour);
    let laid = paint::laid::Paint::Colour(mix.image(), &base);
    let cover = Arc::new(cover);
    let laid = paint::Laid::of(laid, Some(&cover))?;
    let mut step = 1;
    while set.size / step > most && step < paint::TILE {
        step *= 2;
    }
    let mut out = whole(laid.image(), Show::Colour, step);
    // What lies outside the pieces (paint left where they were before) shows
    // on no model: it steps back, so that the pieces can be told.
    let [across, down] = out.size;
    for y in 0..down {
        for x in 0..across {
            let at = |v: usize| i64::from(step) * v as i64 + i64::from(step / 2);
            if !cover.at(at(x), at(y)) {
                let pixel = &mut out[(x, y)];
                *pixel = pixel.lerp_to_gamma(theme::UV_SQUARE, 0.85);
            }
        }
    }
    Some(out)
}

impl Picture {
    /// The picture for `key`, or the last one while that is worked out.
    fn show(
        &mut self,
        ctx: &egui::Context,
        key: &PictureKey,
        work: impl FnOnce() -> Option<ColorImage> + Send + 'static,
    ) -> Option<egui::TextureId> {
        let ready = self
            .answer
            .to(ctx, key, || move || Arc::new(work().unwrap_or_default()))
            .cloned();
        if let Some(image) = ready
            && self.handle.as_ref().is_none_or(|(k, _)| k != key)
        {
            let options = egui::TextureOptions::LINEAR;
            let handle = ctx.load_texture("version painting", image, options);
            self.handle = Some((key.clone(), handle));
        }
        self.handle
            .as_ref()
            .filter(|(k, _)| k.1.0 == key.1.0)
            .map(|(_, handle)| handle.id())
    }
}

/// The corners of the texture, for a picture of all of it.
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));

impl UvEditor {
    /// Whether a version is looked at: no tool works in the editor then.
    pub(crate) fn only_looking(&self) -> bool {
        self.history.open && self.history.comparing.is_some()
    }

    /// Draws the version looked at beside the unwrap now, in `rect`, and
    /// takes the mouse; whether there is one.
    pub(super) fn show_comparing(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        rect: Rect,
        doc: &Document,
        navigation: &tools::NavigationSettings,
    ) -> bool {
        if !self.only_looking() {
            return false;
        }
        let Some(mut comparing) = self.history.comparing.take() else {
            return false;
        };
        let version = doc.scene().versions().iter().find(|v| v.id == comparing.id);
        let Some(version) = version else {
            return false;
        };
        self.under_mouse = None;
        let (band, area) = {
            let (area, band) = rect.split_top_bottom_at_y(rect.bottom() - 34.0);
            (band, area)
        };
        let panes: Vec<(Rect, Pane)> = match comparing.way {
            Way::OnTop => vec![(area, Pane::Both)],
            Way::SideBySide => {
                let (then, now) = if area.width() >= area.height() {
                    area.split_left_right_at_fraction(0.5)
                } else {
                    area.split_top_bottom_at_fraction(0.5)
                };
                vec![(then.shrink(1.0), Pane::Then), (now.shrink(1.0), Pane::Now)]
            }
        };
        // The mouse works in the pane it is over (or was pressed in).
        let at = response
            .interact_pointer_pos()
            .or(response.hover_pos())
            .unwrap_or(area.center());
        let pane = panes
            .iter()
            .find(|(r, _)| r.contains(at))
            .or(panes.first())
            .copied();
        if let Some((pane, _)) = pane {
            self.keep_square_in(pane, super::navigation::Arranged::Looking(comparing.way));
            self.frame_from_request(pane, &[], doc);
            self.navigate(ui, response, pane, navigation);
        }
        let compared = self.compared(ui.ctx(), &mut comparing, version, doc);
        let pictures = self.pictures(ui.ctx(), &mut comparing, version, doc);
        if let (Some((pane, side)), Some(compared)) = (pane, &compared)
            && response.clicked_by(egui::PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
        {
            comparing.lit = self.piece_at(pane, side, compared, comparing.now_shows, at);
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::UV_BACKGROUND);
        for (pane, which) in panes {
            self.paint_pane(
                &painter.with_clip_rect(pane),
                pane,
                which,
                &mut comparing,
                compared.as_ref(),
                pictures,
                doc.scene().texture().size,
                &version.name,
            );
        }
        if comparing.way == Way::SideBySide {
            painter.rect_stroke(
                area,
                0.0,
                egui::Stroke::new(1.0, theme::BORDER),
                egui::StrokeKind::Inside,
            );
        }
        let stop = looking_band(ui, band, &version.name);
        if !stop {
            self.history.comparing = Some(comparing);
        }
        true
    }

    /// What is compared, once worked out (the last while it is worked out
    /// again).
    fn compared(
        &self,
        ctx: &egui::Context,
        comparing: &mut Comparing,
        version: &UvVersion,
        doc: &Document,
    ) -> Option<Arc<Compared>> {
        let (objects, now, key) = self.compared_with(version, doc);
        let id = version.id;
        let work = move || {
            let mut compared = compare(&objects, &now);
            compared.version = id;
            Arc::new(compared)
        };
        comparing.compared.to(ctx, &key, || work);
        // One of another version says nothing about this one.
        let last = comparing.compared.last().filter(|c| c.version == id);
        last.cloned()
    }

    /// The objects of `version` shown: those with the material shown now
    /// (or that it is mostly of), as they share a texture.
    #[allow(clippy::type_complexity)]
    fn compared_with(
        &self,
        version: &UvVersion,
        doc: &Document,
    ) -> (Vec<KeptObject>, Vec<Option<Arc<Mesh>>>, ShapesKey) {
        let material = self.compared_material(version, doc);
        let objects: Vec<KeptObject> = version
            .objects
            .iter()
            .filter(|o| {
                let there = material.as_ref();
                o.materials.is_empty() || there.is_none_or(|m| !o.slots(m).is_empty())
            })
            .cloned()
            .collect();
        let scene = doc.scene();
        let now: Vec<Option<Arc<Mesh>>> = objects
            .iter()
            .map(|o| {
                scene.object(o.id)?;
                Some(scene.evaluated(o.id)?.mesh)
            })
            .collect();
        let itself = |mesh: &Option<Arc<Mesh>>| mesh.clone().map(Itself);
        let key = objects.iter().map(|o| o.id).zip(now.iter().map(itself));
        let key = (version.id, key.collect());
        (objects, now, key)
    }

    /// The material whose texture is compared: the one shown, if the
    /// version has it, else its first painting's or object's.
    fn compared_material(&self, version: &UvVersion, doc: &Document) -> Option<String> {
        let has = |m: &String| version.objects.iter().any(|o| !o.slots(m).is_empty());
        self.shown_material(doc)
            .map(|(name, _)| name)
            .filter(has)
            .or_else(|| version.paint.first().map(|p| p.material.clone()))
            .or_else(|| version.objects.first()?.materials.first().cloned())
    }

    /// The pictures of the painting then and now, as far as they are
    /// ready.
    fn pictures(
        &self,
        ctx: &egui::Context,
        comparing: &mut Comparing,
        version: &UvVersion,
        doc: &Document,
    ) -> [Option<egui::TextureId>; 2] {
        let Some(material) = self.compared_material(version, doc) else {
            return [None, None];
        };
        let colour = colour_of(doc, &material);
        let bits = colour.map(f32::to_bits);
        let (objects, now, shapes_now) = self.compared_with(version, doc);
        let most = ctx.input(|i| i.max_texture_side).max(64) as u32;
        let most = most.min(PICTURE_UP_TO);
        let then = version.painting(&material).and_then(|kept| {
            // The version never changes: only another shows another.
            let painting = Painting::Kept(Itself(Arc::clone(kept)));
            let key = (painting.clone(), (version.id, Vec::new()), bits);
            let (objects, now, material) = (objects.clone(), now.clone(), material.clone());
            comparing.then_picture.show(ctx, &key, move || {
                let shapes: Vec<_> = objects
                    .iter()
                    .zip(&now)
                    .filter_map(|(o, now)| {
                        let mesh = o.mesh_beside(now.as_deref())?;
                        Some((mesh, o.slots(&material)))
                    })
                    .collect();
                picture(&painting, colour, &shapes, most)
            })
        });
        let scene = doc.scene();
        let now = scene.paint().set(&material).and_then(|set| {
            let painting = Painting::Now(Itself(Arc::clone(set)));
            let key = (painting.clone(), shapes_now, bits);
            let slots = |id: ObjectId| {
                let list = scene.material_list(id).into_iter().enumerate();
                let with = list.filter(|(_, m)| m.name == material);
                with.map(|(slot, _)| slot as u32).collect::<Vec<_>>()
            };
            let shapes: Vec<_> = objects
                .iter()
                .zip(now)
                .filter_map(|(o, mesh)| Some((mesh?, slots(o.id))))
                .collect();
            comparing
                .now_picture
                .show(ctx, &key, move || picture(&painting, colour, &shapes, most))
        });
        [then, now]
    }

    /// The piece under `at` in `pane`: its object and polygons.
    fn piece_at(
        &self,
        pane: Rect,
        which: Pane,
        compared: &Compared,
        now_shows: f32,
        at: Pos2,
    ) -> Option<(ObjectId, BTreeSet<FaceId>)> {
        let uv = self.to_uv(pane, at);
        let piece = |side: &Side| {
            // The last drawn lies on top.
            side.shapes.iter().rev().find_map(|s| {
                let (face, _) = s.shape.polygons.iter().rev().find(|(_, corners)| {
                    let corners: Vec<Vec2> = corners.iter().map(|(_, uv)| *uv).collect();
                    inside(&corners, uv)
                })?;
                let faces = s.shape.island_of_face(*face)?;
                Some((s.id, faces.iter().copied().collect()))
            })
        };
        let (then, now) = (&compared.then, &compared.now);
        match which {
            Pane::Then => piece(then),
            Pane::Now => piece(now),
            Pane::Both if now_shows < 0.5 => piece(then).or_else(|| piece(now)),
            Pane::Both => piece(now).or_else(|| piece(then)),
        }
    }

    /// Draws one pane: the texture square with its painting, the pieces,
    /// and what it is.
    #[allow(clippy::too_many_arguments)]
    fn paint_pane(
        &self,
        painter: &egui::Painter,
        pane: Rect,
        which: Pane,
        comparing: &mut Comparing,
        compared: Option<&Arc<Compared>>,
        [then, now]: [Option<egui::TextureId>; 2],
        size: u32,
        name: &str,
    ) {
        painter.rect_filled(pane, 0.0, theme::UV_BACKGROUND);
        let shows = comparing.now_shows;
        match which {
            Pane::Then => self.paint_square(painter, pane, size, then, false),
            Pane::Now => self.paint_square(painter, pane, size, now, false),
            Pane::Both => {
                self.paint_square(painter, pane, size, then, false);
                if let Some(now) = now {
                    let square = Rect::from_two_pos(
                        self.to_screen(pane, Vec2::ZERO),
                        self.to_screen(pane, Vec2::ONE),
                    );
                    painter.image(now, square, WHOLE, Color32::WHITE.gamma_multiply(shows));
                }
            }
        }
        let accent = theme::accent(painter.ctx()).colors();
        if let Some(compared) = compared {
            let sides = [(Pane::Then, &compared.then), (Pane::Now, &compared.now)];
            for (i, (side_of, side)) in sides.into_iter().enumerate() {
                if which != Pane::Both && which != side_of {
                    continue;
                }
                let painted = [then, now][i].is_some();
                let drawn_for = DrawnFor {
                    compared: Itself(Arc::clone(compared)),
                    rect: pane,
                    centre: self.centre,
                    zoom: self.zoom,
                    on_top: which == Pane::Both,
                    painted,
                };
                let kept = &mut comparing.drawn[i];
                if kept.as_ref().is_none_or(|(f, _)| *f != drawn_for) {
                    let lines = self.side_lines(pane, side, side_of, which == Pane::Both, painted);
                    *kept = Some((drawn_for, Arc::new(lines)));
                }
                if let Some((_, lines)) = kept {
                    painter.add(egui::Shape::mesh(Arc::clone(lines)));
                }
                if let Some((id, faces)) = &comparing.lit {
                    let lit = self.lit_piece(pane, side, *id, faces, accent.fill, accent.light);
                    painter.add(egui::Shape::mesh(lit));
                }
            }
        }
        let title = match which {
            Pane::Then => crate::trf!("Then: {}", name),
            Pane::Now => tr("Now").to_string(),
            Pane::Both => crate::trf!("{} (green) over now (white)", name),
        };
        let colour = match which {
            Pane::Now => theme::TEXT,
            _ => theme::HISTORY_TEXT,
        };
        let galley = painter.layout_no_wrap(title, FontId::proportional(13.0), colour);
        let at = pane.left_top() + vec2(10.0, 8.0);
        let behind = Rect::from_min_size(at, galley.size()).expand(4.0);
        painter.rect_filled(behind, 3.0, theme::UV_BACKGROUND.gamma_multiply(0.92));
        painter.galley(at, galley, colour);
        if compared.is_none() {
            painter.text(
                pane.center(),
                Align2::CENTER_CENTER,
                tr("Working it out…"),
                FontId::proportional(13.0),
                theme::TEXT_WEAK,
            );
        }
    }

    /// A side's lines: faint inside its pieces, clearer round them, and
    /// thick round those that moved.
    fn side_lines(
        &self,
        pane: Rect,
        side: &Side,
        of: Pane,
        on_top: bool,
        painted: bool,
    ) -> egui::Mesh {
        let mut out = egui::Mesh::default();
        let near = pane.expand(4.0);
        let line = |out: &mut egui::Mesh, [a, b]: [Vec2; 2], width: f32, colour: Color32| {
            let (a, b) = (self.to_screen(pane, a), self.to_screen(pane, b));
            if near.intersects(Rect::from_two_pos(a, b)) {
                add_line(out, a, b, width, colour);
            }
        };
        let polygons: usize = side.shapes.iter().map(|s| s.shape.polygons.len()).sum();
        let (round, moved) = match of {
            Pane::Then => (theme::HISTORY_LINE.gamma_multiply(0.7), theme::HISTORY_LINE),
            _ if on_top => (theme::UV_BORDER.gamma_multiply(0.7), Color32::WHITE),
            _ => (theme::UV_BORDER.gamma_multiply(0.7), theme::HISTORY_LINE),
        };
        for shape in &side.shapes {
            if !on_top && polygons <= INSIDE_LINES_UP_TO {
                for (uvs, _, border) in &shape.shape.edges {
                    if !border {
                        line(&mut out, *uvs, 1.0, theme::UV_EDGE.gamma_multiply(0.6));
                    }
                }
            }
            let is_moved = |piece: usize| shape.moved.get(piece).copied().unwrap_or(false);
            // A dark rim first, so the lines show on light paint.
            for (piece, uvs) in shape.outlines.iter().filter(|_| painted) {
                let width = if is_moved(*piece) { 4.6 } else { 3.0 };
                line(&mut out, *uvs, width, Color32::from_black_alpha(130));
            }
            for (piece, uvs) in &shape.outlines {
                if !is_moved(*piece) {
                    line(&mut out, *uvs, 1.2, round);
                }
            }
            for (piece, uvs) in &shape.outlines {
                if is_moved(*piece) {
                    line(&mut out, *uvs, 2.6, moved);
                }
            }
        }
        out
    }

    /// The polygons `faces` of object `id` lit in `side`.
    fn lit_piece(
        &self,
        pane: Rect,
        side: &Side,
        id: ObjectId,
        faces: &BTreeSet<FaceId>,
        fill: Color32,
        light: Color32,
    ) -> egui::Mesh {
        let mut out = egui::Mesh::default();
        for shape in side.shapes.iter().filter(|s| s.id == id) {
            // Round them: the sides only one of them has.
            let mut round: HashMap<(scene::EdgeKey, [u32; 4]), [Vec2; 2]> = HashMap::new();
            for (face, corners) in &shape.shape.polygons {
                if !faces.contains(face) {
                    continue;
                }
                let at: Vec<Pos2> = corners
                    .iter()
                    .map(|(_, uv)| self.to_screen(pane, *uv))
                    .collect();
                add_polygon(&mut out, &at, fill.gamma_multiply(0.4));
                for k in 0..corners.len() {
                    let (a, ua) = corners[k];
                    let (b, ub) = corners[(k + 1) % corners.len()];
                    let [p, q] = if a < b { [ua, ub] } else { [ub, ua] };
                    let bits = [p.x, p.y, q.x, q.y].map(f32::to_bits);
                    let key = (scene::EdgeKey::new(a, b), bits);
                    if round.remove(&key).is_none() {
                        round.insert(key, [p, q]);
                    }
                }
            }
            for [a, b] in round.into_values() {
                let (a, b) = (self.to_screen(pane, a), self.to_screen(pane, b));
                add_line(&mut out, a, b, 3.5, light);
            }
        }
        out
    }
}

/// What a pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Then,
    Now,
    Both,
}

/// The band that says the version is only looked at. Whether its button was
/// clicked.
fn looking_band(ui: &mut Ui, band: Rect, name: &str) -> bool {
    ui.painter().rect_filled(band, 0.0, theme::HISTORY_BAND);
    let mut inside = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("only looking")
            .max_rect(band.shrink2(vec2(10.0, 4.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let stop = inside
        .add(egui::Button::new(tr(STOP_LOOKING)))
        .on_hover_text(tr("Back to working on the unwrap"));
    let words = egui::RichText::new(crate::trf!("Only looking at “{}”: nothing changes.", name));
    let words = egui::Label::new(words.color(theme::TEXT)).truncate();
    inside.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add(words.sense(Sense::hover()));
    });
    stop.clicked()
}
