//! Painting with the brush in Paint mode ([decision 0179](../../../../docs/decisions/0179-the-round-brush.md)).
//!
//! A stroke begins where the mouse is pressed on a shape: it paints the
//! texture set of the material there, into its top layer (a "Paint" layer
//! is made if the set has none, and the set itself if the material has
//! none). Every frame of the stroke the layer is given to the document
//! through `Command::SetTextureSet`, merged into one undo step, so the
//! views show the paint as it goes on and undo takes the whole stroke.
//!
//! In the UV Editor (decision 0180) the same brush paints flat on the
//! texture: only inside the UV pieces of the texture set's material, on
//! every shown object that uses it.

mod board;
mod decals;
mod following;
mod laying;
mod lines;
mod on_the_model;
mod own_layer;
mod picking;
mod placing;
mod reference;
pub(crate) mod screen_picking;
mod seeing;
mod shaping;
mod shown;
mod staying;
mod tips;
mod trying;

pub(super) use decals::has_decal;
pub(super) use following::{Follow, far_enough, steadied};
pub(super) use on_the_model::view_of;
pub(super) use seeing::is_solid;

use super::mirroring::{self, ModelMirror};
use super::{LayoutChoice, Workbench, brush_surfaces};
use crate::attributes::colour_picker::PaletteRequest;
use crate::attributes::{BrushSettings, PaintTool};
use crate::drawing::SceneDrawing;
use crate::palette::Mode;
use crate::text::tr;
use crate::transforming::Tool;
use crate::uv_editor::brushing::UvPointer;
use crate::viewport::{BrushEvent, Surface};
use egui::{Key, Modifiers, Ui};
use glam::{Mat4, Vec2, Vec3};
use paint::{BrushKind, DepthMap, Layer, PaintSurface, StrokeCanvas, TextureSet, View};
use scene::{Mesh, ObjectId};
use std::sync::Arc;

/// Merge keys of paint strokes: apart from every other drag's.
const STROKE_KEYS: u64 = 0x5041_494E_0000_0000;

/// The status bar's hint after a press in the UV Editor outside the
/// pieces it can paint (cleared once a stroke starts).
const INSIDE_A_PIECE: &str = crate::text!(
    "Paint inside a UV piece of the selected object: press the left button over one, and drag. \
     To paint another object's pieces, select it."
);

/// Said when a press misses the model: the stroke starts once the drag
/// reaches it.
const GETTING_READY: &str =
    crate::text!("Getting this shape ready to paint on. Try again in a moment.");
const OFF_THE_MODEL: &str =
    crate::text!("Paint on a shape with UVs: drag onto one and the stroke starts there.");
/// The same for the fill tools, which take a click.
const OFF_THE_MODEL_FILL: &str = crate::text!("Nothing there to fill: click a shape that has UVs.");

/// Said while the seam blend brush is away from every seam (decision
/// 0294): it changes nothing there.
pub(crate) const NO_SEAM_UNDER_BRUSH: &str = crate::text!(
    "No seam under the brush: the seam blend brush only evens out the two sides of a UV seam. \
     Stroke along one (Blend seams, 9, shows them)."
);

/// Said when the seam blend brush is used in the UV Editor (decision 0294).
const SEAM_BRUSH_ON_THE_MODEL: &str = crate::text!(
    "The seam blend brush works on the model, where each dab reaches both sides of a seam: \
     stroke along a seam in the 3D view."
);

/// Said when the layer a stroke paints on goes away under it, or the
/// texture's size changes (a script, say).
const LAYER_GONE: &str =
    crate::text!("The stroke stopped: the layer it was painting on has changed or is gone.");

/// How far a stroke goes, in points, before a tip that follows it knows
/// which way it lies.
const A_WAY: f32 = 3.0;

/// How much [ and ] change the brush's size.
pub(super) const SIZE_STEP: f32 = 1.15;

/// Shapes with their slots, and the UV pieces of them.
pub(super) type KeptPieces = (Vec<(Arc<PaintSurface>, Vec<u32>)>, Arc<paint::PieceMap>);

/// The paint brush's state on the workbench.
#[derive(Debug, Default)]
pub(super) struct Brushing {
    /// Each object's shape as the brush sees it, while it is drawn so.
    pub(super) surfaces: brush_surfaces::Surfaces,
    /// The same of the real shape, for objects drawn as something less
    /// ([`Workbench::real_surface`]).
    pub(super) real_surfaces: brush_surfaces::Surfaces,
    /// Heavy ones being made.
    pub(super) preparing: brush_surfaces::Preparing,
    /// The drawing they were last looked through for.
    pub(super) surfaces_for: Option<u64>,
    /// The stroke under way.
    session: Option<BrushSession>,
    /// How long this frame may still wait for its paint.
    patience: laying::Patience,
    /// Where strokes' paint waits, in tests.
    #[cfg(test)]
    paint_gate: Option<laying::Gate>,
    /// The UV pieces the last blur, blend or smudge painted on, and the
    /// shapes they are of ([`Self::pieces_of`]).
    pub(super) pieces: Option<KeptPieces>,
    /// What the last stroke that stayed on something stayed on
    /// ([decision 0354](../../../../docs/decisions/0354-paint-only-here.md)).
    stayed: Option<staying::Stayed>,
    /// What the camera saw at the last stroke's start, for the next one
    /// from the same place.
    seen: Option<seeing::Seen>,
    /// The same of mirror painting's other side.
    other_side: Option<mirroring::OtherSide>,
    /// A colour being taken from the screens (decision 0359).
    pub(super) screen: screen_picking::ScreenPicking,
    /// The vertex colour stroke under way (decision 0205).
    pub(super) vertex: Option<super::vertex_painting::VertexSession>,
    /// Strokes made so far, for their undo merge keys.
    pub(super) strokes: u64,
    /// The surface the viewport showed before Paint mode, put back after.
    surface_before: Option<Surface>,
    /// Whether Paint mode was on last frame.
    on: bool,
    /// What the brush painted on last frame, to switch the views' surface
    /// when it changes (decision 0205).
    painted_on: Option<crate::attributes::PaintOn>,
    /// The paint preview in use before a channel was shown on its own,
    /// for All to put back (decision 0213).
    preview_before: Option<crate::viewport::PaintPreview>,
    /// P was pressed: pick the colour under the mouse (decision 0183).
    pub(super) pick_now: bool,
    /// The Paint page's select arrow is on (decision 0224): clicks select
    /// objects instead of painting.
    pub(super) selecting: bool,
    /// A press picked a colour: the drag that follows paints nothing.
    pub(super) picked_press: bool,
    /// A press began off the model (or outside every UV piece): the
    /// stroke starts where the drag first enters one, as painting
    /// programs do (a review found the whole drag painted nothing).
    entering: bool,
    /// The pick waiting is for a layer's colour swatch, not the brush.
    pub(super) picking_for_swatch: bool,
    /// A colour picked for that swatch, handed to it this frame.
    pub(super) picked_for_swatch: Option<[u8; 3]>,
    /// How big a point and a texel were under the mouse when it was last
    /// over the model (scene units a point, texels a unit), to show a
    /// brush measured on the surface at its size away from it.
    last_scale: Option<(f32, Option<f32>)>,
    /// What the tablet told of its pen, from the app (decision 0184).
    tablet: crate::pen::Tablet,
    /// The pen of the stroke under way, none for a mouse's (decision 0337).
    pub(super) hand: Option<crate::PenState>,
    /// A pen's pressure through the system's touch events.
    pub(super) touch: Option<f32>,
    /// Which way the mouse goes, for the outline of a brush that isn't round
    /// (decision 0349).
    heading: tips::Heading,
    /// Where the last strokes ended, for Shift + click lines, with how many
    /// undo steps there were then: an undone line gives the end before it
    /// back.
    last_ends: Vec<(usize, lines::LastEnd)>,
    /// What was last said of a line that can't be painted.
    line_note: Option<String>,
    /// What a click for such a line was answered with, until something is
    /// painted.
    line_refused: Option<String>,
    /// The line or shape shown before it is painted, as paint
    /// ([decision 0350](../../../../docs/decisions/0350-clean-lines-and-shapes.md)).
    pub(super) trial: trying::Trials,
    /// The brush's ring on a dense shape.
    ring: on_the_model::Rings,
    /// The Shapes tool's shape: being drawn, or waiting to be laid.
    pub(super) shaping: shaping::Shaping,
    /// Whether V is held: a click then sets where clone copies from
    /// (decision 0186).
    v_held: bool,
    /// The material and the Colour changes last said to change how the
    /// brush's colour looks, so they are said once and not at every stroke.
    told_seen: Option<(String, Vec<String>)>,
    /// Where clone copies from, on the texture.
    clone_source: Option<Vec2>,
    /// How far clone copies from, in texels, once the first stroke after
    /// setting the source has fixed it (aligned, as in Substance Painter).
    clone_offset: Option<(i32, i32)>,
    /// The picture projection paints, read by the app.
    stencil: Option<Arc<paint::Stencil>>,
    /// Its box, while it is moved, turned or sized
    /// ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)).
    placing: placing::Placing,
    /// The chosen decal's box, and the decal while it is dragged.
    pub(super) decals: decals::Decals,
    /// The picture shown over the views, made from it when it is needed.
    stencil_texture: Option<StencilTexture>,
    /// The stroke under way on a Painted box in the Material editor
    /// (decision 0282).
    pub(super) box_stroke: Option<super::box_painting::BoxStroke>,
    /// Where the last stroke on a Painted box ended (on the texture), for
    /// Shift + click lines.
    pub(super) box_last_end: Option<Vec2>,
}

impl Brushing {
    /// The UV pieces the brush paints on at `place`, on a texture `size`
    /// texels across: those of the last stroke when they are the same.
    fn pieces_of(&mut self, place: &StrokePlace, size: u32) -> Arc<paint::PieceMap> {
        let on: Vec<(Arc<PaintSurface>, Vec<u32>)> = match place {
            StrokePlace::Model { surface, slots, .. } => {
                vec![(Arc::clone(surface), slots.clone())]
            }
            StrokePlace::Flat { targets, .. } => targets.clone(),
        };
        if let Some((of, map)) = &self.pieces
            && map.size() == size
            && of.len() == on.len()
            && of
                .iter()
                .zip(&on)
                .all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1)
        {
            return Arc::clone(map);
        }
        let shapes = on.iter().map(|(s, slots)| (&**s, slots.as_slice()));
        let map = Arc::new(paint::PieceMap::of(shapes, size));
        self.pieces = Some((on, Arc::clone(&map)));
        map
    }

    /// The projection brush's picture, as shown over the views, if one
    /// is chosen (for the shelf's Stencils tab, decision 0229).
    pub(super) fn stencil_picture(&self) -> Option<egui::TextureId> {
        self.stencil_texture.as_ref().map(|t| t.0.id())
    }

    /// Lets go of the picture shown over the views; it is made again when
    /// next needed.
    pub(super) fn forget_pictures(&mut self) {
        self.stencil_texture = None;
        self.seen = None;
        self.other_side = None;
    }

    /// Whether a stroke is under way.
    pub(super) fn stroking(&self) -> bool {
        self.session.is_some()
    }
}

/// The picture shown over the views, as an egui texture.
#[derive(Clone)]
struct StencilTexture(egui::TextureHandle);

impl std::fmt::Debug for StencilTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("StencilTexture").field(&self.0.id()).finish()
    }
}

/// A stroke under way.
#[derive(Debug)]
struct BrushSession {
    material: String,
    /// The layer it paints on.
    own: own_layer::OwnLayer,
    /// Its picture as the stroke goes, and those of the realism channels
    /// painted with the colour (decision 0207).
    canvases: laying::Canvases,
    /// Its dabs on their way there.
    laying: laying::Laying,
    /// Where it is painted: on the model in a 3D view, or flat in the UV
    /// Editor.
    place: StrokePlace,
    /// The mouse's last place, in screen points (in the UV Editor, the
    /// place on the texture times the zoom).
    last: Vec2,
    since: Option<f32>,
    /// The distance between dabs on the model, in screen points, from the
    /// last dab's size there (none before the first: the brush's own).
    /// Sized in the object or the texture, the brush's size on screen
    /// differs from its viewport size; spacing by that left dots apart (a
    /// review found it). Only for dabs seen from the camera.
    step: Option<f32>,
    /// How far the stroke has gone along the surface since its last dab,
    /// for dabs laid on it (decision 0333).
    trail: paint::Trail,
    /// The next dab's number, for tips that scatter: mirror painting's
    /// other dab has its own dab's.
    seed: u32,
    /// How many world units a screen point spans, and texels a world
    /// unit, where the stroke last was: how far the brush's rim reaches
    /// when its middle is off the shape.
    scale: (f32, Option<f32>),
    key: u64,
    /// The stroke as painted so far, kept with the layer (decision 0179).
    record: paint::StrokeRecord,
    /// What the same step painted before it: the fill under a shape's
    /// outline.
    finished: Vec<paint::StrokeRecord>,
    /// How hard the pen has been pressed lately: a pen lifts as a stroke
    /// ends, and a line on from there begins as wide as the stroke was.
    steady: Option<f32>,
    /// The straight line it is so far, while nothing else was drawn on from
    /// it: laid anew when the pen presses harder.
    line: Option<lines::Laid>,
    /// Whether anything has been painted yet (the record is kept with the
    /// layer when the stroke ends, only then).
    painted: bool,
    /// Paint or erase: the brush's, or erasing with a pen's eraser end
    /// (decision 0184).
    kind: BrushKind,
    /// The pen's pressure at `last` (none for a mouse).
    pressure: Option<f32>,
    /// Where the pointer is, and the brush on its string behind it
    /// (decision 0184), in the same points as `last`.
    follow: Follow,
    /// Whether the next dab is laid where the last was, by a pen pressed
    /// harder there.
    press_harder: bool,
    /// How the pen leans, along the stroke and across it.
    lean: Vec2,
    /// How far the stroke has gone, in the brush's radii.
    gone: f32,
    /// Dabs on the model found this frame, to lay together.
    waiting: Vec<on_the_model::Laid>,
    /// The growing dabs that lie on top wait here until those under them are
    /// laid ([decision 0351](../../../../docs/decisions/0351-leaves-that-grow.md)):
    /// on the model, and flat.
    order: paint::Order<on_the_model::Laid>,
    flat_order: paint::Order<FlatSpot>,
    /// How far apart its dabs lie across the screen or the texture.
    gaps: paint::Gaps,
    /// Whether its last dab is laid: until it goes on.
    ended: bool,
    /// Whether there is something new to give the document.
    to_give: bool,
    /// Which way the stroke goes, in radians, in the same points as
    /// `last` (decision 0185).
    angle: f32,
    /// The triangles the polygon fill tool has filled in this drag, by
    /// shape (decision 0182).
    filled: std::collections::HashSet<(usize, usize)>,
    /// Whether the seam blend brush's dabs this frame found a seam under
    /// them (decision 0294).
    seam_under: bool,
}

/// Where a stroke is painted. (Only one stroke is under way at a time,
/// so the 3D view's larger variant costs nothing worth boxing.)
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
enum StrokePlace {
    /// On the model, in a 3D view.
    Model {
        id: ObjectId,
        slots: Vec<u32>,
        surface: Arc<PaintSurface>,
        model: Mat4,
        view: View,
        /// What the camera sees, the other objects too (decision 0336).
        depth: Arc<DepthMap>,
        camera: tools::Camera,
        size: Vec2,
        /// The other side, when mirror painting (decision 0187).
        mirror: Option<ModelMirror>,
    },
    /// Flat on the texture, in the UV Editor.
    Flat {
        /// Each shown object's shape using the material, and its slots
        /// that do.
        targets: Vec<(Arc<PaintSurface>, Vec<u32>)>,
        /// Which objects those are.
        ids: Vec<ObjectId>,
        /// Screen points per texture width when the stroke began.
        zoom: f32,
        /// Scene units per texture width where the stroke began, for a
        /// brush measured on the surface.
        units_per_uv: f32,
        /// Whether each dab is painted again flipped left and right
        /// (mirror painting, decision 0187).
        mirror: bool,
        /// How far from the mouse, in whole squares, the pieces it paints
        /// lie: past the square, their paint shows on it too.
        away: Vec2,
        /// Whether the texture tiles ([decision 0357](../../../../docs/decisions/0357-tiling-materials.md)):
        /// all of it is painted, from one side on to the other, and
        /// `targets` is the whole square.
        repeats: bool,
    },
}

/// The surface where a stroke begins.
#[derive(Debug, Clone, Copy)]
struct Ground {
    triangle: paint::surface::PaintTriangle,
    /// Where its shape is placed.
    model: Mat4,
    /// How many scene units a screen point spans there.
    per_point: f32,
}

impl Ground {
    /// How wide the grain is under the brush of `settings` here, on a
    /// texture `size` texels across, in the shape's own units.
    fn grain(&self, settings: &BrushSettings, size: f32) -> f32 {
        let texels = paint::surface::texels_per_unit(&self.triangle, self.model, size);
        let radius = settings.screen_radius(self.per_point, texels) * self.per_point;
        let scale = self.model.to_scale_rotation_translation().0;
        let scale = scale.abs().max_element().max(1e-6);
        let texel = texels.map_or(0.0, |t| 1.0 / t.max(1e-6));
        paint::grain::width(radius / scale, texel / scale) * settings.brush.form.grain.coarse
    }
}

impl Ground {
    /// The radius of the brush of `settings` here, on a texture `size`
    /// texels across, in texture widths.
    fn flat_radius(&self, settings: &BrushSettings, size: f32) -> f32 {
        let units = units_per_uv(&self.triangle, &self.model).unwrap_or(1.0);
        let zoom = units / self.per_point.max(1e-9);
        settings.flat_radius(zoom, units, Some(size))
    }
}

/// What a ray from the mouse hits.
pub(super) struct Hit {
    pub(super) id: ObjectId,
    pub(super) world: Vec3,
    pub(super) triangle: usize,
    pub(super) surface: Arc<PaintSurface>,
    pub(super) model: Mat4,
}

impl Workbench {
    /// Paint mode on or off, each frame before the viewport is drawn: the
    /// brush shown in the views, its settings in Attributes, and the
    /// Painted surface while painting.
    pub(super) fn update_paint_mode(&mut self, drawing: &SceneDrawing) {
        let on = self.mode == Mode::Paint;
        if on && !self.brushing.on {
            self.brushing.surface_before = Some(self.viewport.options().surface);
            self.viewport.options_mut().surface = Surface::Painted;
            self.brushing.painted_on = None;
            // The Paint layout (decision 0181), and back after.
            self.swap_layout(LayoutChoice::Paint);
        }
        if !on && self.brushing.on {
            if let Some(before) = self.brushing.surface_before.take()
                && matches!(
                    self.viewport.options().surface,
                    Surface::Painted | Surface::VertexColours
                )
            {
                self.viewport.options_mut().surface = before;
            }
            self.end_stroke();
            self.brushing.vertex = None;
            self.leave_page(LayoutChoice::Paint);
        }
        // What the views show follows what the brush paints on
        // (decision 0205): the painting, or the vertex colours.
        let paint_on = self.attributes.brush.paint_on;
        if on && self.brushing.painted_on != Some(paint_on) {
            if self.brushing.painted_on.is_some() || paint_on != crate::attributes::PaintOn::Texture
            {
                self.viewport.options_mut().surface = match paint_on {
                    crate::attributes::PaintOn::Texture => Surface::Painted,
                    crate::attributes::PaintOn::VertexColours => Surface::VertexColours,
                };
            }
            self.brushing.painted_on = Some(paint_on);
        }
        self.brushing.on = on;
        self.attributes.painting = on;
        // The floating brush bar shows while painting (decision 0213).
        self.attributes.brush_bar_shown = on;
        self.attributes.brush_in_paint_tab =
            self.dock.find_tab(&crate::panel::Panel::Paint).is_some();
        self.attributes.pen = self.pen_near();
        self.viewport.has_reference = self.document.scene().paint().reference().is_some();
        // The brush offers the realism channels while the material shown
        // uses them (decision 0207), noticed
        // whichever tool is in use (a review found the shelf and Paint tab
        // missed a change while the select or move tool was).
        self.attributes.realism = self
            .paint_layers
            .material(&self.document)
            .and_then(|m| self.document.scene().paint().set(&m).map(|s| s.realism))
            .unwrap_or(false);
        self.viewport.set_realism(self.attributes.realism);
        if std::mem::take(&mut self.paint_layers.realistic_preview_asked) {
            self.viewport.options_mut().paint_preview = crate::viewport::PaintPreview::Realistic;
        }
        // With the select arrow, move, rotate or scale chosen (decision
        // 0224), the brush steps aside: clicks select, drags move.
        let hands_busy = self.tool != Tool::Select || self.brushing.selecting;
        self.update_seam_tool(drawing);
        if !on || hands_busy {
            if !on {
                self.brushing.selecting = false;
            }
            self.viewport.set_paint_brush(None);
            self.uv_editor.set_paint_brush(None);
            self.viewport.set_stencil_overlay(None);
            self.uv_editor.set_stencil(None);
            self.viewport.set_mirror_mark(None);
            self.viewport.set_paint_ring(None);
            return;
        }
        // The picture over the views, while projection paints it (decision
        // 0186) or strokes go through it (decision 0353).
        let overlay = (self.picture_shown())
            .then_some(())
            .and(self.brushing.stencil_texture.as_ref())
            .and_then(|texture| {
                let stencil = self.brushing.stencil.as_ref()?;
                let settings = self.attributes.projection;
                let (width, height) = stencil.size();
                Some(crate::viewport::StencilOverlay {
                    texture: texture.0.id(),
                    size: Vec2::new(width as f32, height as f32) * settings.scale.max(0.01),
                    offset: Vec2::from(settings.offset),
                    turn: settings.turn,
                    opacity: settings.shown,
                })
            });
        let on_the_texture = overlay.map(|o| (o.texture, o.opacity));
        self.viewport.set_stencil_overlay(overlay);
        self.uv_editor.set_stencil(on_the_texture);
        // What is under the mouse: the size on screen of a brush measured
        // on the surface, and what it would paint.
        // Pulled along behind the mouse by smoothing, the brush shows where
        // it paints, on its string.
        let pulled = self.pulled();
        self.viewport.set_brush_pulled(pulled);
        self.uv_editor.set_brush_pulled(pulled);
        let hover = self.viewport.pointer().and_then(|mut p| {
            if pulled != Vec2::ZERO
                && let Some(session) = &self.brushing.session
                && matches!(session.place, StrokePlace::Model { .. })
            {
                p.at = session.follow.brush;
            }
            let (hit, beside) = self.reach(drawing, &p.camera, p.size, p.at)?;
            Some((p, hit, beside))
        });
        self.update_brush_shape();
        let settings = self.attributes.brush;
        let mut radius = settings.brush.radius;
        self.attributes.brush_target = Default::default();
        self.show_channel_asked();
        let mut mirror_mark = None;
        let mut ring = None;
        if let Some((pointer, hit, beside)) = &hover {
            let per_point = pointer
                .camera
                .world_per_pixel(hit.world, pointer.size)
                .max(1e-6);
            let texels = self.texture_size().and_then(|size| {
                paint::surface::texels_per_unit(
                    &hit.surface.triangles()[hit.triangle],
                    hit.model,
                    size,
                )
            });
            radius = settings.screen_radius(per_point, texels);
            self.brushing.last_scale = Some((per_point, texels));
            // Where the dab will lie on the surface (decision 0333), and
            // the other side's; seen from the camera it is round on screen.
            ring = self.paint_ring(pointer, hit, *beside, (radius * per_point, texels));
            if self.mirroring() && ring.is_none() {
                let world = hit.model * settings.mirror_axis.reflection() * hit.model.inverse();
                mirror_mark = Some((world.transform_point3(hit.world), radius * per_point));
            }
            let triangle = hit.surface.triangles()[hit.triangle];
            self.attributes.brush_target =
                self.target_of(hit.id, &triangle, hit.model, radius * per_point);
        }
        // Away from the model (the size bar being dragged), a brush measured
        // on the surface or texture shows at its size where the mouse last
        // was over the model.
        if hover.is_none()
            && let Some((per_point, texels)) = self.brushing.last_scale
        {
            radius = settings.screen_radius(per_point, texels);
        }
        // The fill tool and Blend seams have no size: a cross, not a
        // circle.
        let over_a_box = self.box_under_the_pointer();
        let sized = |r: f32| {
            if settings.tool != PaintTool::Brush || over_a_box {
                0.0
            } else {
                r.max(0.5)
            }
        };
        self.viewport
            .set_paint_brush(Some((sized(radius), settings.brush.hardness)));
        self.viewport.set_mirror_mark(mirror_mark);
        self.viewport.set_paint_ring(ring.filter(|_| !over_a_box));
        // The UV Editor's brush: its size on the texture, and what it
        // would paint when the mouse is there instead.
        let mut flat_radius = settings.brush.radius;
        if let Some(pointer) = self.uv_editor.brush_hover()
            && let Some((id, triangle, units_per_uv, _)) = self.flat_ground(drawing, pointer.uv)
        {
            let units_per_point = units_per_uv / pointer.zoom.max(1e-6);
            flat_radius = settings.flat_radius(pointer.zoom, units_per_uv, self.texture_size())
                * pointer.zoom;
            if hover.is_none() {
                let model = drawn_transform(drawing, id);
                self.attributes.brush_target =
                    self.target_of(id, &triangle, model, flat_radius * units_per_point);
            }
        }
        self.uv_editor
            .set_paint_brush(Some((sized(flat_radius), settings.brush.hardness)));
    }

    /// What the brush would paint on `triangle` of object `id` (placed by
    /// `model`), `radius` scene units across, for Attributes.
    fn target_of(
        &self,
        id: ObjectId,
        triangle: &paint::surface::PaintTriangle,
        model: Mat4,
        radius: f32,
    ) -> crate::attributes::BrushTarget {
        let material = self.material_at(id, triangle.slot);
        let set = self.document.scene().paint().set(&material).cloned();
        let size = set
            .as_ref()
            .map_or(self.document.scene().texture().size, |s| s.size);
        let seen = (set.as_deref()).and_then(|set| self.colour_seen(&material, set));
        let layer = set
            .as_ref()
            .and_then(|s| {
                let path = self.paint_target(&material, s)?;
                s.layer(&path)
                    .filter(|l| l.image().is_some() && !l.is_made())
            })
            .map_or_else(|| tr("a new paint layer").to_string(), |l| l.name.clone());
        crate::attributes::BrushTarget {
            layer,
            material,
            texel: texel_width(triangle, model, size),
            radius: Some(radius),
            seen,
        }
    }

    /// The brush's events from the views, after they are drawn.
    pub(super) fn carry_out_brush(&mut self, drawing: &SceneDrawing) {
        // Sculpt mode's brush (decision 0304).
        if self.mode == Mode::Sculpt {
            self.carry_out_sculpt_brush(drawing);
            return;
        }
        self.vertex_colours_from_texture();
        if std::mem::take(&mut self.brushing.pick_now) {
            let picked = match (self.viewport.pointer(), self.uv_editor.brush_hover()) {
                (Some(p), _) => self.pick_on_model(drawing, &p.camera, p.size, p.at),
                (None, Some(p)) => self.pick_flat(drawing, p.uv),
                (None, None) => false,
            };
            if !picked {
                self.note = Some(
                    tr("Point at a shape (or a UV piece) and press P to take its colour.")
                        .to_string(),
                );
            }
        }
        // Blend seams takes the clicks (decision 0293).
        if self.carry_out_seam_clicks(drawing) {
            return;
        }
        let views = self.viewport.take_brush_events();
        let flat = self.uv_editor.take_brush_events();
        self.carry_out_brush_events(drawing, views, flat);
    }

    /// Carries out the brush's events in the 3D views and in the UV Editor.
    fn carry_out_brush_events(
        &mut self,
        drawing: &SceneDrawing,
        views: Vec<BrushEvent>,
        flat: Vec<BrushEvent<UvPointer>>,
    ) {
        let on_vertices =
            self.attributes.brush.paint_on == crate::attributes::PaintOn::VertexColours;
        // The picture's box takes the drags while it is out, and a decal's
        // those that begin on it (decision 0353).
        if self.placing_the_picture() {
            self.carry_out_placing(views, &flat);
            return;
        }
        let views = self.take_decal_drags(drawing, views);
        if self.attributes.brush.tool == PaintTool::Shapes && !self.attributes.picking {
            self.carry_out_shapes(drawing, views, flat);
            return;
        }
        for event in views {
            if let BrushEvent::Pen(pen) = event {
                self.brushing.hand = pen;
                continue;
            }
            if on_vertices {
                // Vertex colours (decision 0205): painted on the model only.
                match event {
                    BrushEvent::Begin(p) | BrushEvent::Line(p) if !self.attributes.picking => {
                        self.begin_vertex_stroke(drawing, &p.camera, p.size, p.at);
                    }
                    BrushEvent::Move(p) => {
                        self.continue_vertex_stroke(drawing, &p.camera, p.size, p.at);
                    }
                    BrushEvent::End => {
                        self.end_vertex_stroke();
                        self.brushing.hand = None;
                    }
                    BrushEvent::Adjust {
                        size,
                        hardness,
                        flow,
                        turn,
                    } => self.adjust_brush((size, hardness, flow, turn)),
                    _ => {}
                }
                continue;
            }
            match event {
                BrushEvent::Begin(p) if self.attributes.picking => {
                    self.attributes.picking = false;
                    self.brushing.picked_press = true;
                    self.pick_on_model(drawing, &p.camera, p.size, p.at);
                }
                BrushEvent::Begin(p) if self.setting_clone_source() => {
                    self.brushing.picked_press = true;
                    if let Some(hit) = self.brush_hit(drawing, &p.camera, p.size, p.at) {
                        let uv = uv_at(
                            &hit.surface.triangles()[hit.triangle],
                            hit.model.inverse().transform_point3(hit.world),
                        );
                        self.set_clone_source(uv);
                    }
                }
                BrushEvent::Begin(p) => {
                    self.begin_stroke(drawing, &p.camera, p.size, p.at);
                    self.brushing.entering = self.brushing.session.is_none();
                }
                BrushEvent::Move(p) if self.brushing.entering => {
                    if self.reach(drawing, &p.camera, p.size, p.at).is_some() {
                        self.brushing.entering = false;
                        self.begin_stroke(drawing, &p.camera, p.size, p.at);
                    }
                }
                BrushEvent::Line(p) => self.begin_line(drawing, board::Pointed::View(p), false),
                BrushEvent::LockedLine(p) => {
                    self.begin_line(drawing, board::Pointed::View(p), true);
                }
                BrushEvent::Move(_) if self.brushing.picked_press => {}
                BrushEvent::Move(p) => self.continue_stroke(p.at),
                BrushEvent::End => {
                    self.let_go_of_stroke();
                    self.brushing.picked_press = false;
                    self.brushing.entering = false;
                    self.brushing.hand = None;
                }
                BrushEvent::Adjust {
                    size,
                    hardness,
                    flow,
                    turn,
                } => self.adjust_brush((size, hardness, flow, turn)),
                BrushEvent::Pen(_) => {}
            }
        }
        for event in flat {
            if let BrushEvent::Pen(pen) = event {
                self.brushing.hand = pen;
                continue;
            }
            if on_vertices {
                if matches!(event, BrushEvent::Begin(_)) {
                    self.note = Some(
                        tr(
                            "Vertex colours belong to the shape's corners: paint them on the \
                         model, not in the UV Editor.",
                        )
                        .to_string(),
                    );
                }
                continue;
            }
            match event {
                BrushEvent::Begin(p) if self.attributes.picking => {
                    self.attributes.picking = false;
                    self.brushing.picked_press = true;
                    self.pick_flat(drawing, p.uv);
                }
                BrushEvent::Begin(p) if self.setting_clone_source() => {
                    self.brushing.picked_press = true;
                    self.set_clone_source(p.uv);
                }
                BrushEvent::Begin(p) => {
                    self.begin_flat_stroke(drawing, p);
                    self.brushing.entering = self.brushing.session.is_none();
                }
                BrushEvent::Move(p) if self.brushing.entering => {
                    if self.flat_ground(drawing, p.uv).is_some() {
                        self.brushing.entering = false;
                        self.begin_flat_stroke(drawing, p);
                    }
                }
                BrushEvent::Line(p) => {
                    self.begin_line(drawing, board::Pointed::Texture(p), false);
                }
                BrushEvent::LockedLine(p) => {
                    self.begin_line(drawing, board::Pointed::Texture(p), true);
                }
                BrushEvent::Move(_) if self.brushing.picked_press => {}
                BrushEvent::Move(p) => self.continue_flat_stroke(p),
                BrushEvent::End => {
                    self.let_go_of_stroke();
                    self.brushing.picked_press = false;
                    self.brushing.entering = false;
                    self.brushing.hand = None;
                }
                BrushEvent::Adjust {
                    size,
                    hardness,
                    flow,
                    turn,
                } => self.adjust_brush((size, hardness, flow, turn)),
                BrushEvent::Pen(_) => {}
            }
        }
        // All of a frame's dabs are laid together, and given to the
        // document once.
        self.give_stroke();
        self.end_if_there();
        self.send_vertex_stroke();
    }

    /// How many texels across the texture of the material being painted
    /// is, for a brush measured on the texture (decision 0217).
    fn texture_size(&self) -> Option<f32> {
        let material = self.paint_layers.material(&self.document)?;
        let set = self.document.scene().paint().set(&material)?;
        Some(set.size as f32)
    }

    /// The Paint page's tool row's view of the tools in use (decision
    /// 0224).
    pub(super) fn paint_hands(&self) -> crate::paint_tools::Hands {
        crate::paint_tools::Hands {
            tool: self.tool,
            selecting: self.brushing.selecting,
            picking: self.attributes.picking,
        }
    }

    /// Takes what the tool row chose: the workbench's tool (through
    /// `set_tool`, so a session under way ends properly), the select arrow,
    /// and picking a colour.
    pub(super) fn set_paint_hands(&mut self, hands: crate::paint_tools::Hands) {
        if hands.tool != self.tool {
            self.set_tool(hands.tool);
            // (Back to painting: what it says of selecting isn't so.)
            if hands.tool == Tool::Select && !hands.selecting {
                self.note = None;
            }
        }
        self.brushing.selecting = hands.selecting;
        self.attributes.picking = hands.picking;
    }

    /// Paint mode's keys: 1 paint, 2 erase, 3 projection, 4 polygon fill,
    /// 5 smudge, 6 clone, 7 blur, 8 the bucket, 9 Blend seams (decision
    /// 0293), P picks a colour (decision 0183), [ and ] the size, Esc back
    /// to the Model mode.
    pub(super) fn paint_keys(&mut self, ui: &Ui) {
        // The Material editor's painting view takes the painter's keys
        // over it (decision 0282).
        if self.mode == Mode::Material && self.material.paint.is_some() {
            self.box_paint_keys(ui);
            return;
        }
        if self.mode != Mode::Paint {
            return;
        }
        // A pen through the system's touch: its pressure this frame.
        if let Some(touch) = crate::pen::touch_pressure(ui.ctx()) {
            self.brushing.touch = touch;
        }
        if crate::focus::typing(ui.ctx()) {
            return;
        }
        let pressed = |ui: &Ui, key: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        // A paint tool's key puts down the select arrow and the transform
        // tools (decision 0224), back to painting.
        let paint_key = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ]
        .into_iter()
        .any(|k| ui.input(|i| i.key_pressed(k) && i.modifiers.is_none()));
        // Q (select, as everywhere) turns the select arrow on here.
        if ui.input(|i| i.key_pressed(Key::Q) && i.modifiers.is_none()) {
            self.brushing.selecting = true;
            self.attributes.picking = false;
        }
        if paint_key {
            self.brushing.selecting = false;
            self.attributes.picking = false;
            if self.tool != Tool::Select {
                self.set_tool(Tool::Select);
                self.note = None;
            }
        }
        if pressed(ui, Key::Num1) {
            self.attributes.brush.tool = PaintTool::Brush;
            self.attributes.brush.brush.kind = BrushKind::Paint;
        }
        if pressed(ui, Key::Num2) {
            self.attributes.brush.tool = PaintTool::Brush;
            self.attributes.brush.brush.kind = BrushKind::Erase;
        }
        if pressed(ui, Key::Num4) {
            self.attributes.brush.choose_fill();
        }
        if pressed(ui, Key::Num8) {
            self.attributes.brush.choose_bucket();
        }
        // Blend seams (decision 0293).
        if pressed(ui, Key::Num9) {
            self.attributes.brush.tool = PaintTool::Seams;
        }
        for (key, kind) in [
            (Key::Num3, BrushKind::Projection),
            (Key::Num5, BrushKind::Smudge),
            (Key::Num6, BrushKind::Clone),
            (Key::Num7, BrushKind::Blur),
        ] {
            if pressed(ui, key) {
                self.attributes.brush.tool = PaintTool::Brush;
                self.attributes.brush.brush.kind = kind;
            }
        }
        // V held: a click sets where clone copies from (V alone does
        // nothing else in Paint mode).
        pressed(ui, Key::V);
        self.brushing.v_held = ui.input(|i| i.key_down(Key::V));
        // A picture to project, read by the app: shown over the views.
        if self.brushing.stencil_texture.is_none()
            && let Some(stencil) = &self.brushing.stencil
        {
            let name = self.attributes.stencil_name.as_deref();
            let name = format!("stencil_{}", name.unwrap_or_default());
            // (No bigger than the graphics card takes; paint has all of it.)
            let most = ui.ctx().input(|i| i.max_texture_side);
            let shown = stencil.picture().fitted(most as u32);
            let (width, height) = shown.size();
            let size = [width as usize, height as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, shown.rgba());
            self.brushing.stencil_texture = Some(StencilTexture(ui.ctx().load_texture(
                name,
                image,
                egui::TextureOptions::LINEAR,
            )));
        }
        self.feel_keys(ui);
        // Enter lays the shape that waits (decision 0350).
        if self.brushing.shaping.under_way() && pressed(ui, Key::Enter) {
            let drawing = self.drawing.summary().drawing.clone();
            self.finish_shape(&drawing);
        }
        // Enter or Esc puts a box away (decision 0353).
        if !egui::Popup::is_any_open(ui.ctx())
            && self.brushing.session.is_none()
            && (self.placing_the_picture() || self.decal_box_out())
            && (pressed(ui, Key::Enter) || pressed(ui, Key::Escape))
        {
            self.put_boxes_away();
        }
        // Esc closing a menu or a pop-up only closes it.
        if self.brushing.session.is_none()
            && !egui::Popup::is_any_open(ui.ctx())
            && pressed(ui, Key::Escape)
            && !self.drop_shape()
        {
            self.mode = Mode::Model;
        }
    }

    /// The brush's keys shared by Paint mode and the Material editor's
    /// painting view (decision 0282): P picks a colour, L mirror
    /// painting, D smoothing, [ and ] the size.
    pub(super) fn feel_keys(&mut self, ui: &Ui) {
        let pressed = |ui: &Ui, key: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(ui, Key::P) {
            self.brushing.pick_now = true;
        }
        if pressed(ui, Key::L) {
            let settings = &mut self.attributes.brush;
            settings.mirror_on = !settings.mirror_on;
            self.note = Some(if settings.mirror_on {
                crate::trf!(
                    "Mirror painting on, across the object's {} axis: each dab is painted on the \
                     other side too. L turns it off.",
                    settings.mirror_axis.name()
                )
            } else {
                tr("Mirror painting off. L turns it on.").to_string()
            });
        }
        if pressed(ui, Key::D) {
            let settings = &mut self.attributes.brush;
            settings.smoothing_on = !settings.smoothing_on;
            self.note = Some(if settings.smoothing_on {
                tr("Smoothing on: the brush follows the pointer on a string. D turns it off.")
                    .to_string()
            } else {
                tr("Smoothing off. D turns it on.").to_string()
            });
        }
        let settings = &mut self.attributes.brush;
        for (key, factor) in [
            (Key::OpenBracket, 1.0 / SIZE_STEP),
            (Key::CloseBracket, SIZE_STEP),
        ] {
            if pressed(ui, key) {
                settings.scale_size(factor);
            }
        }
    }

    /// Whether a press sets where clone copies from: V held with the clone
    /// brush (decision 0186).
    fn setting_clone_source(&self) -> bool {
        self.brushing.v_held && self.attributes.brush.brush.kind == BrushKind::Clone
    }

    /// Clone copies from `uv` from now on; the next stroke fixes how far.
    fn set_clone_source(&mut self, uv: Vec2) {
        self.brushing.clone_source = Some(uv);
        self.brushing.clone_offset = None;
        self.attributes.clone_source_set = true;
        self.note = Some(tr("Clone source set. Paint where the copy should go.").to_string());
    }

    /// Takes the picture `image` (read from a file called `name`) as the
    /// one projection paints (decision 0186), laid over the views.
    pub fn set_stencil(&mut self, name: &str, image: &fileio::image_file::ReadImage) {
        let Some(stencil) = paint::Stencil::new(image.width, image.height, image.rgba.clone())
        else {
            self.note = Some(tr("That picture couldn't be used.").to_string());
            return;
        };
        let picture_for = std::mem::take(&mut self.attributes.picture_for);
        if picture_for == crate::attributes::PictureFor::Decal {
            self.lay_new_decal(name, stencil.picture());
            return;
        }
        if picture_for == crate::attributes::PictureFor::Reference {
            self.set_reference(Some(paint::Reference::new(name, stencil.picture())));
            return;
        }
        self.brushing.stencil = Some(Arc::new(stencil));
        self.brushing.stencil_texture = None;
        self.attributes.stencil_name = Some(name.to_string());
        self.lay_picture_over(name, picture_for);
    }

    /// Carries out what the colour picker asked of the project's palettes
    /// (decision 0183).
    pub(super) fn carry_out_palette_requests(&mut self, actions: &mut Vec<super::WorkbenchAction>) {
        for request in std::mem::take(&mut self.attributes.palette_requests) {
            match request {
                PaletteRequest::Set(palettes, label) => {
                    let command = scene::Command::SetPalettes(palettes);
                    if let Err(why) = self.document.execute_labelled(command, tr(label), None) {
                        self.note = Some(crate::trf!("Couldn't change the palettes: {}.", why));
                        self.note_is_a_mistake();
                    }
                }
                PaletteRequest::Import => {
                    actions.push(super::WorkbenchAction::ImportPalette { path: None });
                }
                PaletteRequest::Export(index) => {
                    actions.push(super::WorkbenchAction::ExportPalette { index, path: None });
                }
            }
        }
    }

    /// The layer the brush paints on in `set` (of `material`): the one
    /// chosen in the Paint layers panel, or else the topmost paint layer.
    /// `None` when neither is there (one is made on painting).
    fn paint_target(&self, material: &str, set: &TextureSet) -> Option<paint::LayerPath> {
        match self.paint_layers.active(material, set) {
            Some(path) => Some(path),
            None => set.top_paint_layer(),
        }
    }

    /// The name of the material in slot `slot` of object `id` (the first
    /// for a slot past the list's end, as the export does).
    pub(super) fn material_at(&self, id: ObjectId, slot: u32) -> String {
        let list = self.document.scene().material_list(id);
        list.get(slot as usize)
            .or(list.first())
            .map(|m| m.name.clone())
            .unwrap_or_default()
    }

    /// Ends the stroke under way, if any, waiting for its paint: its record
    /// joins the layer's strokes (decision 0179), in the stroke's own undo
    /// step.
    fn end_stroke(&mut self) {
        let Some(session) = self.end_what_is_painted() else {
            return;
        };
        if session.laying.let_go.is_some() {
            self.note_end(&session);
        }
    }

    /// [`Self::end_stroke`]; the ended stroke.
    fn end_what_is_painted(&mut self) -> Option<BrushSession> {
        self.give_all();
        self.finish_growing();
        self.give_all();
        let mut session = self.brushing.session.take()?;
        if !session.painted {
            return Some(session);
        }
        let now = self.document.scene().paint().set(&session.material);
        let Some(set) = session.painted_into(now, true) else {
            // The layer went away meanwhile, and what was painted with it.
            return Some(session);
        };
        let command = scene::Command::SetTextureSet {
            material: session.material.clone(),
            set: Some(set),
        };
        if let Err(why) =
            self.document
                .execute_labelled(command, session_label(&session), Some(session.key))
        {
            self.note = Some(crate::trf!("Couldn't paint: {}.", why));
            self.note_is_a_mistake();
        }
        Some(session)
    }

    /// Starts a stroke at `at`, on the shape there.
    fn begin_stroke(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) {
        self.end_stroke();
        let Some((hit, _)) = self.reach(drawing, camera, size, at) else {
            self.note = Some(self.nothing_there(drawing, (camera, size), at));
            return;
        };
        // Its own texture first, if it shares the standard material
        // (decision 0232).
        let material = self.material_at(hit.id, hit.surface.triangles()[hit.triangle].slot);
        let material = self.own_for(hit.id, &material);
        // The seam blend brush's shape, with its seams (decision 0294).
        let seam_shape = (self.attributes.brush.tool == PaintTool::Brush
            && self.attributes.brush.brush.kind == BrushKind::SeamBlend
            && !self.pen().is_some_and(|p| p.eraser))
        .then(|| {
            let slots = self.slots_of(hit.id, &material);
            (hit.id.get(), Arc::clone(&hit.surface), slots)
        });
        let of = material.clone();
        let (place, begins) = self.place_on(drawing, hit, material.clone(), (camera, size), None);
        if self.start_session(material, place, at, begins) {
            self.forget_where_to_paint();
            if let Some((id, surface, slots)) = seam_shape
                && let Some(size) = self
                    .brushing
                    .session
                    .as_ref()
                    .map(|s| s.canvases.colour.image().size())
            {
                let shape = self.seam_brush_shape(id, &of, &surface, &slots, size);
                if let Some(session) = self.brushing.session.as_mut() {
                    session.canvases.colour.set_seams(shape);
                }
            }
            self.note_colour_used();
            self.stroke_to(at);
        }
    }

    /// Why nothing is painted at `at`: nothing there takes paint.
    fn nothing_there(
        &self,
        drawing: &SceneDrawing,
        (camera, size): (&tools::Camera, Vec2),
        at: Vec2,
    ) -> String {
        if self.brushing.preparing.busy() {
            tr(GETTING_READY).to_string()
        } else if let Some(name) = self.without_uvs_at(drawing, camera, size, at) {
            crate::trf!(
                "{} has no UVs yet, so paint has nowhere to go: UV → Lay out → Unwrap makes \
                 some.",
                name
            )
        } else if self.attributes.brush.tool == PaintTool::Fill {
            tr(OFF_THE_MODEL_FILL).to_string()
        } else {
            tr(OFF_THE_MODEL).to_string()
        }
    }

    /// Stops saying where to paint, once something is.
    fn forget_where_to_paint(&mut self) {
        let said = [
            INSIDE_A_PIECE,
            OFF_THE_MODEL,
            OFF_THE_MODEL_FILL,
            GETTING_READY,
        ];
        let refused = self.brushing.line_refused.take();
        if refused.is_some() && self.note == refused {
            self.note = None;
        }
        if said.iter().any(|s| self.note.as_deref() == Some(tr(s))) {
            self.note = None;
        }
    }

    /// A stroke's place on the model where `hit` is, painting `material`,
    /// and what it begins on. `reach` is the box of the view it may paint
    /// in, when that goes past the view's edges.
    fn place_on(
        &mut self,
        drawing: &SceneDrawing,
        hit: Hit,
        material: String,
        (camera, size): (&tools::Camera, Vec2),
        reach: Option<(Vec2, Vec2)>,
    ) -> (StrokePlace, (Vec2, Ground)) {
        let slots = self.slots_of(hit.id, &material);
        let view = view_of(camera, size);
        let reach = reach.unwrap_or((Vec2::ZERO, size));
        let depth = self.depth_seen(drawing, &hit, &view, reach);
        let mirror = self.mirroring().then(|| {
            let axis = self.attributes.brush.mirror_axis;
            let shape = (&hit.surface, hit.model);
            ModelMirror::new(axis, shape, &view, reach, &mut self.brushing.other_side)
        });
        let triangle = hit.surface.triangles()[hit.triangle];
        let start_uv = uv_at(&triangle, hit.model.inverse().transform_point3(hit.world));
        let ground = Ground {
            triangle,
            model: hit.model,
            per_point: camera.world_per_pixel(hit.world, size).max(1e-6),
        };
        let place = StrokePlace::Model {
            id: hit.id,
            slots,
            surface: hit.surface,
            model: hit.model,
            view,
            depth,
            camera: *camera,
            size,
            mirror,
        };
        (place, (start_uv, ground))
    }

    /// Starts a stroke in the UV Editor at `pointer`, on the piece there.
    fn begin_flat_stroke(&mut self, drawing: &SceneDrawing, pointer: UvPointer) {
        self.end_stroke();
        if self.attributes.brush.tool == PaintTool::Brush
            && self.attributes.brush.brush.kind == BrushKind::SeamBlend
            && !self.pen().is_some_and(|p| p.eraser)
        {
            self.note = Some(tr(SEAM_BRUSH_ON_THE_MODEL).to_string());
            return;
        }
        let Some((id, triangle, units_per_uv, away)) = self.flat_ground(drawing, pointer.uv) else {
            let why = if self.brushing.preparing.busy() {
                GETTING_READY
            } else {
                INSIDE_A_PIECE
            };
            self.note = Some(tr(why).to_string());
            return;
        };
        let material = self.material_at(id, triangle.slot);
        let material = self.own_for(id, &material);
        let (place, begins) = self.place_flat(
            drawing,
            (id, triangle),
            &material,
            (units_per_uv, away),
            pointer,
        );
        let at = pointer.uv * pointer.zoom.max(1e-6);
        if self.start_session(material, place, at, begins) {
            self.forget_where_to_paint();
            self.note_colour_used();
            self.stroke_to(at);
        }
    }

    /// A stroke's place flat on the texture where `pointer` is, over
    /// `triangle` of object `id`, painting `material`, and what it begins
    /// on.
    fn place_flat(
        &mut self,
        drawing: &SceneDrawing,
        (id, triangle): (ObjectId, paint::surface::PaintTriangle),
        material: &str,
        (units_per_uv, away): (f32, Vec2),
        pointer: UvPointer,
    ) -> (StrokePlace, (Vec2, Ground)) {
        let (mut targets, mut ids) = (Vec::new(), Vec::new());
        let repeats = self.tiles(material);
        if repeats {
            targets.push((Arc::new(paint::flat::whole_square(0)), vec![0]));
        }
        for shown in crate::uv_editor::shown_objects(&self.document) {
            if repeats {
                break;
            }
            let Some(mesh) = drawn_mesh(drawing, shown) else {
                continue;
            };
            let slots = self.slots_of(shown, material);
            if !slots.is_empty() {
                let surface = self.brush_surface(shown, &mesh);
                targets.push((surface, slots));
                ids.push(shown);
            }
        }
        let zoom = pointer.zoom.max(1e-6);
        let ground = Ground {
            triangle,
            model: drawn_transform(drawing, id),
            per_point: units_per_uv / zoom,
        };
        let place = StrokePlace::Flat {
            targets,
            ids,
            zoom,
            units_per_uv,
            mirror: self.mirroring(),
            away,
            repeats,
        };
        (place, (pointer.uv + away, ground))
    }

    /// Whether `material`'s texture tiles (decision 0357).
    pub(super) fn tiles(&self, material: &str) -> bool {
        let set = self.document.scene().paint().set(material);
        set.is_some_and(|set| set.repeats)
    }

    /// What a stroke at `uv` in the UV Editor lies on: [`Self::flat_hit`],
    /// or, where the shown material's texture tiles, all of it.
    pub(super) fn flat_ground(
        &mut self,
        drawing: &SceneDrawing,
        uv: Vec2,
    ) -> Option<(ObjectId, paint::surface::PaintTriangle, f32, Vec2)> {
        let shown = self.uv_editor.shown_material(&self.document);
        let Some((material, _)) = shown.filter(|(m, _)| self.tiles(m)) else {
            return self.flat_hit(drawing, uv);
        };
        for id in crate::uv_editor::shown_objects(&self.document) {
            let Some(mesh) = drawn_mesh(drawing, id) else {
                continue;
            };
            if !self.surface_ready(id, &mesh.0, mesh.1, false) {
                return None;
            }
            let slots = self.slots_of(id, &material);
            let surface = self.brush_surface(id, &mesh);
            let model = drawn_transform(drawing, id);
            // (Any of its triangles will do: it tells how big the texture
            // lies on the shape.)
            let found = (surface.triangles().iter())
                .filter(|t| slots.contains(&t.slot))
                .find_map(|t| Some((*t, units_per_uv(t, &model)?)));
            if let Some((triangle, units)) = found {
                return Some((id, triangle, units, Vec2::ZERO));
            }
        }
        None
    }

    /// Whether a stroke begun now mirrors (decision 0187): mirror painting
    /// is on and the brush is one that mirrors (the pen's eraser end
    /// does).
    fn mirroring(&self) -> bool {
        let settings = &self.attributes.brush;
        settings.mirror_on
            && (settings.tool != PaintTool::Brush || mirroring::mirrors(settings.brush.kind))
    }

    /// The slots of object `id` holding `material`.
    pub(super) fn slots_of(&self, id: ObjectId, material: &str) -> Vec<u32> {
        let list = self.document.scene().material_list(id);
        (0..list.len().max(1) as u32)
            .filter(|s| self.material_at(id, *s) == material)
            .collect()
    }

    /// The shown object whose paint shows at `uv` in the UV Editor: its id,
    /// the triangle there, how many scene units a texture width covers
    /// there, and how many whole squares away the triangle lies, for one
    /// past the square.
    pub(super) fn flat_hit(
        &mut self,
        drawing: &SceneDrawing,
        uv: Vec2,
    ) -> Option<(ObjectId, paint::surface::PaintTriangle, f32, Vec2)> {
        for id in crate::uv_editor::shown_objects(&self.document) {
            let Some(mesh) = drawn_mesh(drawing, id) else {
                continue;
            };
            if !self.surface_ready(id, &mesh.0, mesh.1, false) {
                return None;
            }
            let surface = self.brush_surface(id, &mesh);
            let Some((triangle, away)) = paint::flat::triangle_shown_at(&surface, uv) else {
                continue;
            };
            let model = drawn_transform(drawing, id);
            let t = surface.triangles()[triangle];
            let units = units_per_uv(&t, &model).unwrap_or(1.0);
            return Some((id, t, units, away));
        }
        None
    }

    /// Opens a stroke on `material`'s texture set (made if missing, with a
    /// paint layer on top if it has none), painted at `place`, starting at
    /// `at`. False when there is nothing to paint on.
    /// The texel rows of the trim row at `uv` (where the texture
    /// repeats), on a `size`-pixel texture, when the brush stays in its
    /// row (decision 0202).
    fn trim_row_at(&self, uv: Vec2, size: f32) -> Option<std::ops::Range<u32>> {
        if !self.attributes.brush.trim_row || !uv.y.is_finite() {
            return None;
        }
        let v = uv.y.rem_euclid(1.0);
        let trim = self.document.scene().trim();
        let row = trim.rows.iter().find(|r| (r.bottom..=r.top).contains(&v))?;
        let top = ((1.0 - row.top) * size).floor().max(0.0) as u32;
        let bottom = ((1.0 - row.bottom) * size).ceil().max(0.0) as u32;
        (top < bottom).then_some(top..bottom)
    }

    /// Shows the channel asked for in the Paint tab (decision 0213) by
    /// choosing its paint preview, and tells the tab which one shows.
    fn show_channel_asked(&mut self) {
        use crate::attributes::channel_view::ChannelView;
        if let Some(asked) = self.attributes.channel_asked.take() {
            let now = self.viewport.options().paint_preview;
            let shows_one = ChannelView::of(now) != ChannelView::All
                || (now == crate::viewport::PaintPreview::Unlit
                    && self.attributes.channel_shown == ChannelView::Colour);
            match asked.preview() {
                Some(preview) => {
                    if !shows_one {
                        self.brushing.preview_before = Some(now);
                    }
                    self.viewport.options_mut().paint_preview = preview;
                }
                None => {
                    let back = self.brushing.preview_before.take().unwrap_or_default();
                    self.viewport.options_mut().paint_preview = back;
                }
            }
            self.attributes.channel_shown = asked;
        }
        let now = self.viewport.options().paint_preview;
        let shown = self.attributes.channel_shown;
        // Colour shows as Unlit; any other change (the Shading button)
        // means the whole painting again.
        if !(shown == ChannelView::Colour && now == crate::viewport::PaintPreview::Unlit) {
            self.attributes.channel_shown = ChannelView::of(now);
        }
    }

    /// Keeps the brush's colour in Used lately (decision 0213) when the
    /// stroke starting paints it.
    pub(super) fn note_colour_used(&mut self) {
        let brush = &self.attributes.brush;
        if brush.tool == PaintTool::Fill || brush.brush.kind == BrushKind::Paint {
            let [r, g, b, _] = brush.brush.color;
            crate::colour_shelf::note_used(&mut self.used_colours, [r, g, b]);
        }
    }

    /// The layer of `set` a stroke goes on, if it can take one, and whether
    /// it goes on the layer's mask. The chosen layer's mask when that is
    /// chosen (decision 0182); the chosen layer when it's a paint layer;
    /// else a new one, above the chosen layer or on top (decision 0181).
    fn painted_layer(&self, material: &str, set: &TextureSet) -> (Option<paint::LayerPath>, bool) {
        let target = self.paint_target(material, set);
        let layer = target.as_ref().and_then(|p| set.layer(p));
        // (On a smart mask, touch-ups: decision 0356.)
        let on_mask = self.paint_layers.editing_mask() && layer.is_some_and(|l| l.mask.is_some());
        // Not a gradient layer: it's made from its settings (decision
        // 0194), so a stroke goes on a new layer above it.
        let paintable = |l: &Layer| on_mask || (l.image().is_some() && !l.is_made());
        let takes = layer.is_some_and(paintable);
        (target.filter(|_| takes), on_mask)
    }

    /// Why nothing is painted on `material` now, if nothing would be seen
    /// or erased.
    fn refused(&self, material: &str) -> Option<String> {
        let set = self.document.scene().paint().set(material)?;
        let (target, on_mask) = self.painted_layer(material, set);
        let above = self.paint_layers.active(material, set);
        let erases = self.pen().is_some_and(|p| p.eraser)
            || self.attributes.brush.brush.kind == BrushKind::Erase;
        let layer = target.as_ref().and_then(|p| set.layer(p));
        if let Some(layer) = layer.filter(|l| l.locked && erases && !on_mask) {
            return Some(shown::nothing_to_erase(&layer.name));
        }
        // (The eraser makes no layer: it has its own words for that.)
        if target.is_none() && erases {
            return None;
        }
        let path = target.as_deref().or(above.as_deref());
        self.hidden_from_the_brush(material, set, path, target.is_none())
    }

    fn start_session(
        &mut self,
        material: String,
        place: StrokePlace,
        at: Vec2,
        begins: (Vec2, Ground),
    ) -> bool {
        match self.open_session(material, place, at, begins) {
            Ok((session, set)) => {
                self.take_up(session, &set);
                true
            }
            Err(why) => {
                self.note = Some(why).filter(|w| !w.is_empty());
                false
            }
        }
    }

    /// Makes `session` the stroke under way, on its layer of `set`: that
    /// layer is chosen, and what its colour will look like told.
    fn take_up(&mut self, mut session: BrushSession, set: &TextureSet) {
        let material = session.material.clone();
        let (layer, on_mask) = (session.own.path().clone(), session.own.on_mask);
        self.paint_layers.show_material(&material);
        self.paint_layers.choose(&material, layer.clone(), on_mask);
        if !on_mask && session.kind != BrushKind::Erase {
            self.tell_colour_seen(&material, set, &layer);
        }
        // The colour painted with, shown as Before in the picker.
        let [r, g, b, _] = self.attributes.brush.brush.color;
        self.attributes.colour.before = [r, g, b];
        self.brushing.strokes += 1;
        session.key = STROKE_KEYS | self.brushing.strokes;
        // (The seam brush readies the seams under each dab on the canvas.)
        session.laying.apart = session.kind != BrushKind::SeamBlend;
        #[cfg(test)]
        session.laying.wait_at(self.brushing.paint_gate.as_ref());
        self.brushing.session = Some(session);
    }

    /// A stroke on `material` at `place`, begun at `at` with nothing painted
    /// yet, and the texture set with the layer it goes on. It changes
    /// nothing: a line or a shape is tried out this way before it is
    /// painted. Or why nothing can be painted (with nothing to say, "").
    fn open_session(
        &mut self,
        material: String,
        place: StrokePlace,
        at: Vec2,
        (start_uv, ground): (Vec2, Ground),
    ) -> Result<(BrushSession, TextureSet), String> {
        if let Some(why) = self.refused(&material) {
            return Err(why);
        }
        let scene = self.document.scene();
        let mut set = match scene.paint().set(&material) {
            Some(set) => (**set).clone(),
            None => match TextureSet::new(scene.texture().size) {
                Some(set) => set,
                None => return Err(String::new()),
            },
        };
        let (target, on_mask) = self.painted_layer(&material, &set);
        let erases = self.pen().is_some_and(|p| p.eraser)
            || self.attributes.brush.brush.kind == BrushKind::Erase;
        let mut new = None;
        let layer = match target {
            Some(path) => path,
            // The eraser on a fill, gradient or other made layer: a new
            // empty layer would take the stroke and nothing would change.
            None if erases => {
                return Err(tr(
                    "Nothing to erase here: the eraser takes paint off a paint layer. Choose \
                         one in Paint layers, or lower this layer's opacity or paint its mask.",
                )
                .to_string());
            }
            None => {
                let above = self.paint_layers.active(&material, &set);
                let path = set.add_paint_layer(tr("Paint"), above.as_deref());
                new = Some(above);
                match path {
                    Some(path) => path,
                    None => return Err(String::new()),
                }
            }
        };
        let Some(chosen) = set.layer(&layer) else {
            return Err(String::new());
        };
        let image = match (&chosen.mask, on_mask) {
            (Some(mask), true) => mask.painting(),
            _ => match chosen.image() {
                Some(image) => image.clone(),
                None => return Err(String::new()),
            },
        };
        let own = own_layer::OwnLayer::at(layer, on_mask, image.clone(), new);
        let mut brush = self.attributes.brush.brush;
        let pen_erases = self.pen().is_some_and(|p| p.eraser);
        // The realism channels painted with the colour (decision 0207):
        // the brush's ticked ones as it paints, every one the layer has as
        // it erases; not on masks, nor by effect brushes.
        let erasing = pen_erases || brush.kind == BrushKind::Erase;
        let locked = chosen.locked && !on_mask;
        let mut channels = Vec::new();
        if set.realism && !on_mask && matches!(brush.kind, BrushKind::Paint | BrushKind::Erase) {
            let wanted: Vec<(paint::Channel, [u8; 4])> = if erasing {
                paint::Channel::ALL
                    .into_iter()
                    .filter(|c| chosen.channels.get(*c).is_some())
                    .map(|c| (c, [0; 4]))
                    .collect()
            } else {
                self.attributes.brush.channel_values()
            };
            for (channel, value) in wanted {
                let image = match chosen.channels.get(channel) {
                    Some(paint::ChannelPart::Paint(image)) => image.clone(),
                    _ => match paint::Image::new(set.size) {
                        Some(image) => image,
                        None => continue,
                    },
                };
                let mut canvas = StrokeCanvas::new(image);
                canvas.lock(locked);
                canvas.keep_to_rows(self.trim_row_at(start_uv, set.size as f32));
                channels.push((channel, canvas, value));
            }
        }
        // The picture its tip is, for a brush; a fill has no tip.
        let fills = self.attributes.brush.tool == PaintTool::Fill;
        let picture = self.tip_picture().filter(|_| !fills);
        for (_, canvas, _) in &mut channels {
            canvas.set_tip(picture.clone());
        }
        if fills {
            let filling = self.attributes.brush.filling();
            (brush.tip, brush.form) = (filling.tip, filling.form);
        }
        let mut canvas = StrokeCanvas::new(image);
        canvas.set_tip(picture.clone());
        canvas.lock(locked);
        if matches!(
            brush.kind,
            BrushKind::Smudge | BrushKind::Blur | BrushKind::Blend
        ) {
            canvas.set_pieces(self.brushing.pieces_of(&place, set.size));
        }
        let repeats = matches!(place, StrokePlace::Flat { repeats: true, .. });
        let size = canvas.image().size() as f32;
        // (On the texture, wherever its piece lies.)
        let on_it = |uv: Vec2| Vec2::new(uv.x.rem_euclid(1.0), (1.0 - uv.y).rem_euclid(1.0)) * size;
        let texel = on_it(start_uv);
        // Kept to the trim row it starts in (decision 0202).
        canvas.keep_to_rows(self.trim_row_at(start_uv, size));
        // Kept to where it may paint (decision 0354).
        let area = self.stays_on(&place, (start_uv, &ground.triangle), set.size)?;
        for (_, canvas, _) in &mut channels {
            canvas.stay_on(area.clone());
        }
        canvas.stay_on(area);
        let view_size = match &place {
            StrokePlace::Model { size, .. } => *size,
            StrokePlace::Flat { .. } => Vec2::ZERO,
        };
        // Painted through a stencil, colour and channels alike (decision
        // 0353).
        let through = self.through_stencil(view_size);
        for (_, canvas, _) in &mut channels {
            canvas.set_through(through.clone());
        }
        canvas.set_through(through);
        // Where the effect brushes take colours from (decision 0186).
        match brush.kind {
            BrushKind::Projection => match &self.brushing.stencil {
                Some(stencil) => {
                    let placed = self.picture_at(stencil, view_size);
                    canvas.set_source(paint::Source::Stencil(placed));
                }
                None => {
                    return Err(tr(
                        "Choose a picture to project first: Picture…, at the top of the Paint tab.",
                    )
                    .to_string());
                }
            },
            BrushKind::Clone => {
                let Some(source) = self.brushing.clone_source else {
                    return Err(tr("Hold V and click where to copy from, then paint.").to_string());
                };
                let offset = *self.brushing.clone_offset.get_or_insert_with(|| {
                    let d = on_it(source) - texel;
                    (d.x.round() as i32, d.y.round() as i32)
                });
                canvas.set_source(if repeats {
                    paint::Source::Around(offset.0, offset.1)
                } else {
                    paint::Source::Offset(offset.0, offset.1)
                });
            }
            _ => {}
        }
        let pen = self.pen();
        if pen.is_some_and(|p| p.eraser) {
            brush.kind = BrushKind::Erase;
        }
        // Colour unticked (realism channels only): the stroke lays no
        // colour, kept so when it is painted again.
        brush.color = self.attributes.stroke_colour();
        // The stroke's own number: how many the layer has. Its bristles and
        // how it rounds colours go by it, the same when painted again.
        let seed = match (&chosen.mask, on_mask) {
            (Some(mask), true) => mask.strokes.len(),
            _ => chosen.strokes.len(),
        } as u32;
        canvas.set_laying(paint::Laying::Fine, seed);
        for (_, canvas, _) in &mut channels {
            canvas.set_laying(paint::Laying::Fine, seed);
        }
        let grain = if brush.tip.has_grain() && repeats {
            // (In texture widths, so that it tiles.)
            let radius = ground.flat_radius(&self.attributes.brush, size);
            paint::grain::width(radius, 1.0 / size) * brush.form.grain.coarse
        } else if brush.tip.has_grain() {
            ground.grain(&self.attributes.brush, size)
        } else {
            0.0
        };
        // (Growing is a picture's: nothing of it stays with another tip.)
        if brush.tip != paint::Tip::Picture {
            brush.form.grow = None;
        }
        let record = paint::StrokeRecord {
            form: brush.form,
            picture: picture.map(|p| Arc::clone(p.alpha())),
            grain,
            seed,
            locked,
            kind: brush.kind,
            color: brush.color,
            hardness: brush.hardness,
            flow: brush.flow,
            through: brush.through,
            dabs: Vec::new(),
            fills: Vec::new(),
            figures: Vec::new(),
            tip: brush.tip,
            alignment: brush.alignment,
            laying: paint::Laying::Fine,
            repeats,
        };
        let session = BrushSession {
            material,
            own,
            canvases: laying::Canvases {
                colour: canvas,
                channels,
            },
            laying: Default::default(),
            place,
            last: at,
            since: None,
            step: None,
            trail: paint::Trail::default(),
            seed: 0,
            scale: self.brushing.last_scale.unwrap_or((1.0, None)),
            key: 0,
            record,
            finished: Vec::new(),
            steady: pen.map(|p| p.pressure),
            line: None,
            painted: false,
            filled: Default::default(),
            kind: brush.kind,
            pressure: pen.map(|p| p.pressure),
            follow: Follow::begin(at, pen.map(|p| p.pressure)),
            press_harder: false,
            lean: Vec2::ZERO,
            gone: 0.0,
            waiting: Vec::new(),
            order: Default::default(),
            flat_order: Default::default(),
            gaps: Default::default(),
            ended: false,
            to_give: false,
            angle: 0.0,
            seam_under: false,
        };
        Ok((session, set))
    }
}

/// A dab found flat on the texture: its place there times the zoom, the pen's
/// pressure, which way the stroke goes in the same points, in radians, and
/// how the pen leans.
type FlatSpot = (Vec2, Option<f32>, f32, Vec2);

/// Paints `spots` (places on the texture times the zoom) flat on the
/// texture. Whether any dab landed.
fn flat_dabs(
    session: &mut BrushSession,
    settings: &BrushSettings,
    spots: &[(Vec2, Option<f32>)],
    bend: &paint::Bend,
) -> bool {
    let brush = session.own_brush(settings);
    let mut dabs = Vec::new();
    for &(spot, pressure) in spots {
        let dab = (spot, pressure, bend.at(spot), session.lean);
        session.flat_order.found(&brush, dab, &mut dabs);
    }
    lay_flat(session, settings, &dabs);
    !spots.is_empty()
}

/// Lays `dabs` flat on the texture, in order.
fn lay_flat(
    session: &mut BrushSession,
    settings: &BrushSettings,
    dabs: &[(FlatSpot, paint::Sprout)],
) {
    let StrokePlace::Flat {
        targets,
        zoom,
        units_per_uv,
        mirror,
        away,
        repeats,
        ..
    } = &session.place
    else {
        return;
    };
    // The brush's radius in texture widths.
    let size = session.canvases.colour.image().size() as f32;
    let radius = settings.flat_radius(*zoom, *units_per_uv, Some(size));
    let mut brush = settings.brush;
    brush.kind = session.kind;
    let still = brush.turns() == paint::Turns::Fixed;
    for &((spot, pressure, way, lean), sprout) in dabs {
        let uv = spot / *zoom + *away;
        let centre = Vec2::new(uv.x * size, (1.0 - uv.y) * size);
        let radius = radius * settings.size_pressure.share(pressure);
        let strength = settings.flow_pressure.share(pressure);
        brush.radius = radius * size;
        // In texels, row 0 at the top: the other way up from the UVs. A
        // brush that doesn't turn lies across the texture.
        let angle = if still { 0.0 } else { -way };
        // The dab, then flipped left and right when mirroring (decision
        // 0187), its tip turned the mirrored way.
        let mut sides = vec![(uv, centre, angle)];
        if *mirror {
            let flipped = mirroring::flipped_uv(uv);
            let centre = Vec2::new(flipped.x * size, centre.y);
            sides.push((flipped, centre, std::f32::consts::PI - angle));
        }
        // Both sides have one number, so tips that scatter match.
        let seed = session.seed;
        session.seed += 1;
        session.gone = (session.record).gone_on(session.gone, uv.extend(0.0), radius);
        for (n, (uv, centre, angle)) in sides.into_iter().enumerate() {
            let dab = paint::flat::FlatDab {
                centre,
                radius: radius * size,
                strength,
                angle,
                seed,
                lean,
                mirrored: n > 0,
                gone: session.gone,
                sprout,
            };
            let lay = |canvas: &mut StrokeCanvas, brush: &paint::Brush| {
                if *repeats {
                    paint::flat::paint_wrapped_dab(canvas, brush, &dab);
                    return;
                }
                for (surface, slots) in targets {
                    paint::flat::paint_flat_dab(canvas, surface, slots, brush, &dab);
                }
            };
            lay(&mut session.canvases.colour, &brush);
            // The realism channels too (decision 0207).
            for (_, canvas, value) in &mut session.canvases.channels {
                let mut brush = brush;
                brush.color = *value;
                lay(canvas, &brush);
            }
            session.record.dabs.push(paint::DabRecord {
                mirrored: n > 0,
                lean,
                sprout,
                ..paint::DabRecord::flat(uv, radius, strength).turned(angle)
            });
        }
    }
}

/// The polygon fill tool at `at` (screen points in the stroke's view, or
/// the place on the texture times the zoom): fills the polygon, UV piece
/// or material there, once per drag (decision 0182). Whether it filled
/// anything new.
fn fill_at(session: &mut BrushSession, settings: &BrushSettings, at: Vec2) -> bool {
    let brush = settings.filling();
    // The shapes and the triangle under `at` on each.
    let mut hits: Vec<(usize, Arc<PaintSurface>, Vec<u32>, usize)> = Vec::new();
    match &session.place {
        StrokePlace::Model {
            slots,
            surface,
            model,
            camera,
            size,
            mirror,
            ..
        } => {
            let inverse = model.inverse();
            let ray = camera.ray_through(at, *size);
            let origin = inverse.transform_point3(ray.origin);
            let direction = inverse.transform_vector3(ray.direction);
            let mut rays = vec![(origin, direction)];
            // And the reflected ray, when mirroring (decision 0187).
            if let Some(mirror) = mirror {
                rays.push((
                    mirror.reflect.transform_point3(origin),
                    mirror.reflect.transform_vector3(direction),
                ));
            }
            for (origin, direction) in rays {
                if let Some((_, triangle)) = surface.hit(origin, direction) {
                    hits.push((0, Arc::clone(surface), slots.clone(), triangle));
                }
            }
        }
        StrokePlace::Flat {
            targets,
            zoom,
            mirror,
            away,
            repeats,
            ..
        } => {
            let mut uv = at / *zoom + *away;
            if *repeats {
                uv = Vec2::new(uv.x.rem_euclid(1.0), uv.y.rem_euclid(1.0));
            }
            let mut uvs = vec![uv];
            if *mirror {
                uvs.push(mirroring::flipped_uv(uv));
            }
            for uv in uvs {
                for (i, (surface, slots)) in targets.iter().enumerate() {
                    if let Some(triangle) = paint::flat::triangle_at(surface, uv)
                        && slots.contains(&surface.triangles()[triangle].slot)
                    {
                        hits.push((i, Arc::clone(surface), slots.clone(), triangle));
                    }
                }
            }
        }
    }
    let mut filled = false;
    for (shape, surface, slots, triangle) in hits {
        if session.filled.contains(&(shape, triangle)) {
            continue;
        }
        let area = paint::fill::fill_area(&surface, triangle, settings.fill_area(), &slots);
        paint::fill::fill_triangles(&mut session.canvases.colour, &surface, &area, &brush);
        for (_, canvas, value) in &mut session.canvases.channels {
            let mut brush = brush;
            brush.color = *value;
            paint::fill::fill_triangles(canvas, &surface, &area, &brush);
        }
        session.filled.extend(area.iter().map(|t| (shape, *t)));
        session.record.fills.push(paint::FillRecord {
            face: surface.triangles()[triangle].face,
            by: settings.fill_area(),
        });
        filled = true;
    }
    filled
}

/// How many scene units a texture width covers on `triangle` of a shape
/// placed by `model`; `None` for one with no area.
fn units_per_uv(triangle: &paint::surface::PaintTriangle, model: &Mat4) -> Option<f32> {
    let world = triangle.points.map(|p| model.transform_point3(p));
    let area = (world[1] - world[0]).cross(world[2] - world[0]).length();
    let uvs = triangle.uvs;
    let flat = (uvs[1] - uvs[0]).perp_dot(uvs[2] - uvs[0]).abs();
    (flat > 1e-12 && area > 1e-12).then(|| (area / flat).sqrt())
}

/// The shape drawn for object `id`, if it has polygons.
pub(super) fn drawn_mesh(
    drawing: &SceneDrawing,
    id: ObjectId,
) -> Option<(Arc<Mesh>, mesh::Hardness)> {
    drawing
        .items
        .iter()
        .find(|i| i.id == id && !i.outline && i.cage.is_none() && i.drawn.face_count() > 0)
        .map(|i| (Arc::clone(&i.drawn), i.hardness))
}

/// Where object `id` is drawn in the world.
pub(super) fn drawn_transform(drawing: &SceneDrawing, id: ObjectId) -> Mat4 {
    drawing
        .items
        .iter()
        .find(|i| i.id == id && !i.outline && i.cage.is_none())
        .map_or(Mat4::IDENTITY, |i| i.transform)
}

/// The UV at `point` (in the shape's own space, on `triangle`'s plane).
fn uv_at(triangle: &paint::surface::PaintTriangle, point: Vec3) -> Vec2 {
    let [a, b, c] = triangle.points;
    let (v0, v1, v2) = (b - a, c - a, point - a);
    let (d00, d01, d11) = (v0.dot(v0), v0.dot(v1), v1.dot(v1));
    let (d20, d21) = (v2.dot(v0), v2.dot(v1));
    let denom = d00 * d11 - d01 * d01;
    if denom.abs() < 1e-12 {
        return triangle.uvs[0];
    }
    let v = (d11 * d20 - d01 * d21) / denom;
    let w = (d00 * d21 - d01 * d20) / denom;
    let u = 1.0 - v - w;
    triangle.uvs[0] * u + triangle.uvs[1] * v + triangle.uvs[2] * w
}

/// How wide one texture pixel is on `triangle` (placed by `model`) in a
/// texture `size` pixels across, in centimetres.
fn texel_width(triangle: &paint::surface::PaintTriangle, model: Mat4, size: u32) -> Option<f32> {
    let world = triangle.points.map(|p| model.transform_point3(p));
    let mut most = 0.0f32;
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let length = world[a].distance(world[b]);
        let texels = (triangle.uvs[a] - triangle.uvs[b]).length() * size as f32;
        if length > 1e-6 {
            most = most.max(texels / length);
        }
    }
    (most > 0.0).then(|| 1.0 / most)
}

/// The undo step's name for `session`: a fill says so.
fn session_label(session: &BrushSession) -> &'static str {
    if !session.record.figures.is_empty() || !session.finished.is_empty() {
        if session.kind == BrushKind::Erase {
            tr("Erase a shape")
        } else {
            tr("Paint a shape")
        }
    } else if session.record.fills.is_empty() {
        stroke_label(session.kind)
    } else if session.kind == BrushKind::Erase {
        tr("Erase by filling")
    } else {
        tr("Fill with colour")
    }
}

/// The undo step's name for a stroke of `kind`.
pub(super) fn stroke_label(kind: BrushKind) -> &'static str {
    match kind {
        BrushKind::Paint => tr("Paint stroke"),
        BrushKind::Erase => tr("Erase stroke"),
        BrushKind::Smudge => tr("Smudge stroke"),
        BrushKind::Blend => tr("Blend stroke"),
        BrushKind::Blur => tr("Blur stroke"),
        BrushKind::HueShift => tr("Hue shift stroke"),
        BrushKind::Projection => tr("Projection stroke"),
        BrushKind::Clone => tr("Clone stroke"),
        BrushKind::SeamBlend => tr("Seam blend stroke"),
    }
}

#[cfg(test)]
mod uv_at_tests {
    use super::*;

    #[test]
    fn the_uv_at_a_point_follows_the_triangle() {
        let surface = PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
        for t in surface.triangles() {
            let middle = (t.points[0] + t.points[1] + t.points[2]) / 3.0;
            let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
            assert!(uv_at(t, middle).distance(uv) < 1e-4);
            assert!(uv_at(t, t.points[1]).distance(t.uvs[1]) < 1e-4);
        }
    }
}
