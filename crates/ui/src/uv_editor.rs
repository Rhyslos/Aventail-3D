//! The UV Editor panel ([decision 0096](../../../docs/decisions/0096-uv-editor.md)):
//! the selected objects' UVs, laid flat on the texture square.
//!
//! It shows the UVs of every selected object with a shape, each polygon's
//! outline, island borders a little brighter, and in the Points, Edges,
//! Polygons and UV modes what is selected, in the accent colour. Clicks and
//! box drags select the same points, edges and polygons as the viewport
//! (one selection, seen in both); in the UV mode a click takes the whole
//! island. It moves like the viewport (the project lead's choice): the
//! navigation controls pan (a flat view has nothing to orbit), the wheel
//! zooms at the mouse, H frames the texture square and Z the selection.
//!
//! With the Move, Rotate, Scale or all-gizmos tool, a flat gizmo moves,
//! turns and scales the selected UVs (see [`gizmo`]).
//!
//! In Paint mode the left button paints on the texture instead of
//! selecting (see [`brushing`]); with Blend seams it marks seams, drawn
//! by [`seam_lines`].

use crate::focus;
use crate::marks::{self, Marks};
use crate::palette::Mode;
use crate::selecting::SelectKeys;
use crate::text::tr;
use crate::theme;
use crate::transforming::{SnapSettings, Tool};
use egui::{Align2, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, vec2};
use glam::Vec2;
pub(crate) use menus::{density_text, texture_menu, trim_menu};
pub(crate) use navigation::UvFrame;
use painting::{GridTexture, add_polygon, stretch_note};
pub(crate) use picking::element_kind;
use picking::{Hit, PICK_DISTANCE};
use scene::{Combine, Document, Element, ElementKind, ObjectId, ObjectKind};
use shape::{UvShape, inside, segment_distance};
use std::collections::HashMap;
use std::sync::Arc;
use tools::{DragKind, NavigationSettings};

/// Accessible name of the UV Editor's drawing, and the label tests look for.
pub(crate) const UV_EDITOR_LABEL: &str = crate::text!("UV Editor view");

/// More polygons than this in a shown object, and its UVs aren't drawn (a heavy imported shape): drawing them would freeze the window.
pub(crate) const UV_POLYGONS_UP_TO: usize = 300_000;

pub(crate) mod brushing;
pub(crate) mod checking;
pub(crate) mod comparing;
pub(crate) mod explain;
pub(crate) mod gizmo;
pub(crate) mod history;
mod in_words;
mod kept;
mod menus;
mod navigation;
mod painted;
mod painting;
mod picking;
pub(crate) mod placing;
mod player;
pub(crate) mod seam_lines;
mod shape;

/// A drag in the editor.
#[derive(Debug, Clone, Copy, PartialEq)]
enum EditorDrag {
    /// Moving the view.
    Navigate(DragKind),
    /// A selection box, from where it started.
    Box { from: Pos2, how: Combine },
    /// The gizmo (the drag itself is in `UvEditor::gizmo`).
    Gizmo,
}

/// The UV Editor's own selection, while it doesn't follow the viewport's
/// (decision 0239).
pub(crate) type OwnSelection = std::collections::BTreeMap<ObjectId, scene::ElementSelection>;

/// A shape cut down to the pieces holding a selection: the whole shape and
/// the selection it was made from, and what is left of it.
type Isolated = (
    Arc<scene::Mesh>,
    scene::ElementSelection,
    Option<Arc<UvShape>>,
);

/// The UV Editor's view and state.
#[derive(Debug, Clone)]
pub(crate) struct UvEditor {
    /// The UV at the middle of the panel.
    centre: Vec2,
    /// Screen points per texture width.
    zoom: f32,
    /// Whether the view has been fitted to the panel yet.
    fitted: bool,
    /// Whether the painted texture was last shown three by three.
    tiling: bool,
    /// How its place is shared with Unwrap History, and the UVs' part of it.
    arranged: Option<(navigation::Arranged, Rect)>,
    /// Where it was drawn last frame, to tell whether the mouse is over it.
    rect: Option<Rect>,
    drag: Option<EditorDrag>,
    cache: HashMap<ObjectId, Option<Arc<UvShape>>>,
    /// The lines and warnings' tint as last drawn, while nothing they
    /// show changes.
    lines: kept::Kept<()>,
    tints: kept::Kept<Arc<uv::warnings::Warnings>>,
    /// The frame asked for from the menu, for the next frame.
    frame_request: Option<UvFrame>,
    /// The pass it was last drawn in: a panel not drawn lately isn't
    /// under the mouse, wherever it was.
    shown_pass: Option<u64>,
    /// Where the mouse was last seen in the window. On Windows, pressing
    /// Alt can make the window report the mouse gone until it moves again;
    /// Alt + A over the editor must still mean the pieces then.
    last_pointer: Option<Pos2>,
    /// A drag of the gizmo, if one is going on.
    gizmo: Option<gizmo::GizmoDrag>,
    /// Whether the left button went down on the gizmo (so letting go
    /// without moving selects nothing).
    pressed_on_gizmo: bool,
    /// Counts gizmo drags, for their undo merge keys.
    sessions: u64,
    /// The undo merge key of a number dragged in the Exact menu, while
    /// the drag goes on.
    exact_drag: Option<u64>,
    /// What was under the mouse here last frame, for the viewport to
    /// light up (decision 0103).
    under_mouse: Option<(ObjectId, Element)>,
    /// The numbered checker image shown behind the UVs, and the colours
    /// it was made in (decision 0107).
    grid: Option<([[u8; 3]; 2], GridTexture)>,
    /// The texture picture shown behind the UVs (decision 0244): the
    /// picture (as a pointer) and mip level it was made from.
    picture: Option<((usize, u32), GridTexture)>,
    /// The painted texture shown behind the UVs (decision 0177).
    painted: Option<painted::PaintedShown>,
    /// Whether that is what lies behind the UVs now.
    on_paint: bool,
    /// Whether any picture lies behind the UVs: a painted texture, one
    /// of one's own, or the numbered checker.
    on_image: bool,
    /// The next one, while it is being made.
    painted_next: painted::NextPicture,
    /// The Unwrap History panel (decision 0346).
    history: history::HistoryPanel,
    /// Whether numbers are written on pieces (decision 0115).
    numbers: bool,
    /// Whether polygons are coloured by texels per screen pixel (decision
    /// 0247).
    player_texels: bool,
    /// Drawn plain, for painting (decision 0225): the objects' names at
    /// the top, no 0 and 1 beside the square, no notes along the bottom.
    plain: bool,
    /// The name drawn at the top while plain, as last drawn.
    title: Option<String>,
    /// Measuring, while it's on (decision 0115).
    measure: Option<checking::Measuring>,
    /// The always-on warnings, for the document as it was last drawn.
    warnings: Option<checking::WarningCache>,
    /// Whether choices are explained while pointing (decision 0116).
    explain: bool,
    /// Why Suggest seams would put each shape's seams where it would.
    reasons: HashMap<ObjectId, explain::SeamReasons>,
    /// What was pointed at and its explanation, while explaining.
    pointed: Option<(explain::Pointed, String)>,
    /// The paint brush, in Paint mode (decision 0180).
    brush: brushing::UvBrush,
    /// The seams the Blend seams tool picks from, in Paint mode
    /// (decision 0295).
    seam_lines: Option<seam_lines::UvSeamLines>,
    /// Where the notes along the bottom were last drawn (the pieces on
    /// the left, the texture on the right): the paint tools keep off them
    /// (decision 0215).
    notes: [Option<Rect>; 2],
    /// What moves snap to (decision 0237).
    snap_to: placing::UvSnap,
    /// What the gizmo turns and scales about.
    pivot: placing::UvPivot,
    /// The point of your own, placed with Ctrl + click.
    own_pivot: Option<Vec2>,
    /// How the Exact menu shows sizes, and the turn typed there.
    exact_units: placing::ExactUnits,
    exact_turn: f32,
    /// Whether only the pieces holding the selection are shown, and
    /// those shapes as last worked out (decision 0239).
    isolate: bool,
    isolated: HashMap<ObjectId, Isolated>,
    /// The editor's own selection, while it doesn't follow the
    /// viewport's, and a count that goes up as it changes.
    own: Option<OwnSelection>,
}

impl Default for UvEditor {
    fn default() -> Self {
        Self {
            snap_to: placing::UvSnap::default(),
            pivot: placing::UvPivot::default(),
            own_pivot: None,
            exact_units: placing::ExactUnits::default(),
            exact_turn: 90.0,
            isolate: false,
            isolated: HashMap::new(),
            own: None,
            centre: Vec2::splat(0.5),
            zoom: 300.0,
            fitted: false,
            tiling: false,
            arranged: None,
            rect: None,
            drag: None,
            cache: HashMap::new(),
            lines: kept::Kept::default(),
            tints: kept::Kept::default(),
            frame_request: None,
            shown_pass: None,
            last_pointer: None,
            gizmo: None,
            pressed_on_gizmo: false,
            sessions: 0,
            exact_drag: None,
            under_mouse: None,
            grid: None,
            picture: None,
            player_texels: false,
            painted: None,
            on_paint: false,
            on_image: false,
            painted_next: Default::default(),
            history: Default::default(),
            numbers: false,
            plain: false,
            title: None,
            measure: None,
            warnings: None,
            explain: false,
            reasons: HashMap::new(),
            pointed: None,
            brush: brushing::UvBrush::default(),
            seam_lines: None,
            notes: [None, None],
        }
    }
}

/// Everything the editor needs from the rest of the window this frame.
pub(crate) struct UvContext<'a> {
    pub(crate) mode: Mode,
    pub(crate) navigation: &'a NavigationSettings,
    pub(crate) select_keys: SelectKeys,
    /// The tool in use: the move, rotate and scale tools show the gizmo.
    pub(crate) tool: Tool,
    /// How snapping works.
    pub(crate) snap: SnapSettings,
    /// Whether polygons are coloured by how evenly they lie (the
    /// viewport's Stretch view, decision 0102).
    pub(crate) stretch: bool,
    /// What is under the mouse in the viewport, lit up here too
    /// (decision 0103).
    pub(crate) outside_hover: Option<(ObjectId, Element)>,
    /// The numbered checker's colours while the viewport shows it
    /// (decision 0107): the editor shows it behind the UVs.
    pub(crate) grid: Option<[[u8; 3]; 2]>,
    /// The texture picture and its mip level while the viewport shows
    /// the Texture picture surface (decision 0244): the editor shows it
    /// behind the UVs, as it is.
    pub(crate) picture: Option<(&'a std::sync::Arc<crate::viewport::Picture>, u32)>,
    /// What the player sees of each shown object, while the editor colours
    /// texels per screen pixel (decision 0247).
    pub(crate) player: Option<
        &'a std::collections::HashMap<
            ObjectId,
            std::sync::Arc<std::collections::BTreeMap<scene::FaceId, bake::player::Seen>>,
        >,
    >,
    /// The painted textures while the viewport shows the Painted surface
    /// (decision 0177): the editor shows its shape's behind the UVs.
    pub(crate) painted: Option<&'a [crate::paint_view::PaintedTexture]>,
    /// Which of the painting's channels the views show (decision 0213):
    /// the editor shows the same.
    pub(crate) channel: crate::attributes::channel_view::ChannelView,
    /// How pieces are grouped onto textures, for the overlap warnings.
    pub(crate) texture_groups: checking::TextureGroups,
    /// What explaining choices needs (decision 0116).
    pub(crate) explain: explain::ExplainContext,
    /// Whether the selection is drawn larger still, rims wider (decision
    /// 0126).
    pub(crate) high_contrast: bool,
}

/// The objects whose UVs are shown: the selected ones with a shape, in
/// selection order (an instance shows its original's).
pub(crate) fn shown_objects(doc: &Document) -> Vec<ObjectId> {
    doc.selection()
        .into_iter()
        .filter(|id| {
            doc.scene().object(*id).is_some_and(|o| {
                o.kind.has_shape() && !matches!(o.kind, ObjectKind::Group | ObjectKind::Curve(_))
            })
        })
        .collect()
}

/// Why a selected object's UVs aren't drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Missing {
    /// They all are.
    None,
    /// It has more than [`UV_POLYGONS_UP_TO`] polygons.
    TooHeavy,
    /// It has none: a remeshed shape, say, before it is unwrapped.
    Uvs,
}

impl UvEditor {
    /// Lets go of the pictures behind the UVs; they are made again when
    /// next shown.
    pub(crate) fn forget_pictures(&mut self) {
        self.grid = None;
        self.picture = None;
        self.painted = None;
        self.painted_next = Default::default();
        self.history.forget_pictures();
    }

    /// Lets go of what it worked out from the shapes shown (their UVs,
    /// the warnings, the lines as last drawn), as the tab sleeps; worked
    /// out again when next shown.
    pub(crate) fn sleep(&mut self) {
        self.cache.clear();
        self.isolated.clear();
        self.lines.clear();
        self.tints.clear();
        self.warnings = None;
    }

    /// Lets go of what it worked out once its panel is closed (called each
    /// frame before the panels are drawn).
    pub(crate) fn rest_while_closed(&mut self, ctx: &egui::Context) {
        let pass = ctx.cumulative_pass_nr();
        if self.shown_pass.is_some_and(|p| p + 1 < pass) {
            self.shown_pass = None;
            self.sleep();
        }
    }

    /// Every UV edge of the objects shown here, once each, in the
    /// texture's units: the layout export (decision 0244).
    pub(crate) fn layout_lines(&mut self, doc: &Document) -> Vec<[Vec2; 2]> {
        self.shapes(doc)
            .iter()
            .flat_map(|(_, shape)| shape.edges.iter().map(|(line, _, _)| *line))
            .collect()
    }

    /// Whether the gizmo or a selection box is being dragged.
    pub(crate) fn dragging(&self) -> bool {
        self.dragging_gizmo()
            || matches!(self.drag, Some(EditorDrag::Box { .. } | EditorDrag::Gizmo))
    }

    /// Whether a brush stroke is under way.
    pub(crate) fn stroking(&self) -> bool {
        self.brush.capture.stroking()
    }

    /// Whether a drag is moving the view (panning or zooming).
    pub(crate) fn navigating(&self) -> bool {
        matches!(self.drag, Some(EditorDrag::Navigate(_)))
    }

    /// Whether the mouse is over the editor (as drawn last frame).
    pub(crate) fn hovered(&self, ctx: &egui::Context) -> bool {
        let pass = ctx.cumulative_pass_nr();
        if self.shown_pass.is_none_or(|p| p + 1 < pass) {
            return false;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos()).or(self.last_pointer);
        self.rect
            .zip(pointer)
            .is_some_and(|(rect, at)| rect.contains(at))
    }

    /// Whether its own keys count now: it is the part clicked last, or
    /// reached with a key (decision 0375), wherever the mouse rests.
    pub(crate) fn has_the_keys(&self, ctx: &egui::Context) -> bool {
        crate::focus::keys_go_to(ctx) == Some(crate::panel::Panel::UvEditor)
    }

    /// Where `uv` is on screen, as drawn last frame.
    pub(crate) fn screen_of(&self, uv: Vec2) -> Option<Pos2> {
        Some(self.to_screen(self.rect?, uv))
    }

    /// Whether only the pieces holding the selection are shown.
    pub(crate) fn isolating(&self) -> bool {
        self.isolate
    }

    /// Shows only the pieces holding the selection (or everything).
    pub(crate) fn set_isolating(&mut self, isolate: bool, _doc: &Document) {
        self.isolate = isolate;
        self.isolated.clear();
    }

    /// Whether the editor keeps its own selection.
    pub(crate) fn own_selection(&self) -> bool {
        self.own.is_some()
    }

    /// Keeps a selection of its own, starting from the viewport's (or
    /// follows the viewport's again).
    pub(crate) fn set_own_selection(&mut self, own: bool, doc: &Document) {
        self.own = own.then(|| {
            shown_objects(doc)
                .into_iter()
                .filter_map(|id| Some((id, doc.elements(id)?.clone())))
                .collect()
        });
        self.isolated.clear();
    }

    /// The editor's own selection, while it keeps one.
    pub(crate) fn own(&self) -> Option<&OwnSelection> {
        self.own.as_ref()
    }

    /// Object `id`'s selected elements, as the editor uses them.
    pub(crate) fn selected(&self, doc: &Document, id: ObjectId) -> scene::ElementSelection {
        match &self.own {
            Some(own) => own.get(&id).cloned().unwrap_or_default(),
            None => doc.elements(id).cloned().unwrap_or_default(),
        }
    }

    /// `shape` cut down to the pieces holding object `id`'s selection,
    /// while isolating (worked out again when the shape or the selection
    /// changes).
    fn isolated_shape(
        &mut self,
        doc: &Document,
        id: ObjectId,
        shape: &UvShape,
    ) -> Option<Arc<UvShape>> {
        let selected = self.selected(doc, id);
        if let Some((mesh, was, cut)) = self.isolated.get(&id)
            && Arc::ptr_eq(mesh, &shape.mesh)
            && *was == selected
        {
            return cut.clone();
        }
        let mesh = &shape.mesh;
        let touched: Vec<scene::FaceId> = mesh
            .faces()
            .filter(|(f, list)| {
                selected.contains(Element::Polygon(*f))
                    || list.iter().any(|v| selected.contains(Element::Point(*v)))
                    || mesh
                        .topology()
                        .face_edges(*f)
                        .iter()
                        .any(|e| selected.contains(Element::Edge(*e)))
            })
            .map(|(f, _)| f)
            .collect();
        let cut = if touched.is_empty() {
            None
        } else {
            let keep: std::collections::BTreeSet<scene::FaceId> =
                uv::pieces::pieces_holding(mesh, &touched)
                    .into_iter()
                    .flatten()
                    .collect();
            let gone: Vec<scene::FaceId> = mesh
                .faces()
                .map(|(f, _)| f)
                .filter(|f| !keep.contains(f))
                .collect();
            let mut sub = (**mesh).clone();
            sub.delete_faces(&gone);
            UvShape::of(Arc::new(sub)).map(Arc::new)
        };
        self.isolated
            .insert(id, (Arc::clone(&shape.mesh), selected, cut.clone()));
        cut
    }

    /// Object `id`'s `mesh` as the editor shows it: while isolating, only
    /// the pieces holding the selection (for tools that work on what is
    /// shown, such as the UV brushes).
    pub(crate) fn shown_mesh(
        &mut self,
        doc: &Document,
        id: ObjectId,
        mesh: Arc<scene::Mesh>,
    ) -> Arc<scene::Mesh> {
        if !self.isolate {
            return mesh;
        }
        let shape = match self.cache.get(&id) {
            Some(Some(shape)) if Arc::ptr_eq(&shape.mesh, &mesh) => Some(Arc::clone(shape)),
            _ => UvShape::of(Arc::clone(&mesh)).map(Arc::new),
        };
        shape
            .and_then(|shape| self.isolated_shape(doc, id, &shape))
            .map_or(mesh, |cut| Arc::clone(&cut.mesh))
    }

    /// What moves snap to, for the Snap menu.
    pub(crate) fn snap_to_mut(&mut self) -> &mut placing::UvSnap {
        &mut self.snap_to
    }

    /// What the gizmo turns and scales about, for the Pivot menu, and the
    /// point of your own.
    pub(crate) fn pivot_mut(&mut self) -> (&mut placing::UvPivot, Option<Vec2>) {
        (&mut self.pivot, self.own_pivot)
    }

    /// The Exact menu, for the selection in `mode`: a typed change is
    /// recorded at once, one undo step.
    pub(crate) fn exact_menu(&mut self, ui: &mut Ui, doc: &mut Document, mode: Mode) {
        let (targets, bounds) = gizmo::uv_targets_with(doc, mode, self.own.as_ref());
        let pixels = doc.scene().texture().size;
        let outcome = placing::exact_menu(
            ui,
            &mut self.exact_units,
            &mut self.exact_turn,
            bounds,
            pixels,
        );
        // One drag of a number is one undo step: its changes share a key
        // until the drag ends.
        let drag_key = self.exact_drag.filter(|_| outcome.dragging);
        self.exact_drag = drag_key;
        let (Some(change), Some((lo, hi))) = (outcome.change, bounds) else {
            return;
        };
        let (transform, label) = match change {
            placing::ExactChange::Move(by) => (glam::Affine2::from_translation(by), tr("Move UVs")),
            placing::ExactChange::Scale(f) => (
                gizmo::about((lo + hi) / 2.0, glam::Affine2::from_scale(f)),
                tr("Scale UVs"),
            ),
            placing::ExactChange::Turn(degrees) => (
                gizmo::about(
                    self.pivot.spot(lo, hi, self.own_pivot),
                    glam::Affine2::from_angle(degrees.to_radians()),
                ),
                tr("Rotate UVs"),
            ),
        };
        let key = drag_key.unwrap_or_else(|| {
            self.sessions += 1;
            gizmo::UV_GIZMO_KEY | (1 << 40) | self.sessions
        });
        if outcome.dragging {
            self.exact_drag = Some(key);
        }
        let _ = gizmo::record(doc, &targets, transform, label, key);
    }

    /// The texture place under screen point `at`, as last drawn.
    pub(crate) fn uv_of(&self, at: Pos2) -> Option<Vec2> {
        Some(self.to_uv(self.rect?, at))
    }

    /// What is under the mouse in the editor, if the mouse is over it.
    pub(crate) fn under_mouse(&self, ctx: &egui::Context) -> Option<(ObjectId, Element)> {
        self.hovered(ctx).then_some(self.under_mouse).flatten()
    }

    /// Object `id`'s lines as last drawn (for tests).
    #[cfg(test)]
    pub(crate) fn lines_drawn(&self, id: ObjectId) -> Option<Vec<Arc<egui::Mesh>>> {
        self.lines.last(id).map(<[_]>::to_vec)
    }

    /// Whether the gizmo is being dragged.
    pub(crate) fn dragging_gizmo(&self) -> bool {
        self.gizmo.is_some()
    }

    /// Cancels a drag of the gizmo, putting everything back (Esc).
    pub(crate) fn cancel_gizmo(&mut self, doc: &mut Document) {
        if let Some(mut drag) = self.gizmo.take() {
            drag.cancel(doc);
        }
        if self.drag == Some(EditorDrag::Gizmo) {
            self.drag = None;
        }
    }

    /// Where the gizmo's middle is drawn last frame, if it is (for tests).
    #[cfg(test)]
    pub(crate) fn gizmo_centre(&self, doc: &Document, cx_mode: Mode) -> Option<Pos2> {
        let (_, bounds) = gizmo::uv_targets_with(doc, cx_mode, self.own.as_ref());
        let (min, max) = bounds?;
        Some(self.to_screen(self.rect?, (min + max) / 2.0))
    }

    /// The shown objects' UVs, worked out again where their shapes changed.
    fn shapes(&mut self, doc: &Document) -> Vec<(ObjectId, Arc<UvShape>)> {
        let ids = shown_objects(doc);
        self.cache.retain(|id, _| ids.contains(id));
        let mut out = Vec::new();
        for id in ids {
            let Some(evaluated) = doc.scene().evaluated(id) else {
                continue;
            };
            let fresh = match self.cache.get(&id) {
                Some(Some(shape)) => !Arc::ptr_eq(&shape.mesh, &evaluated.mesh),
                Some(None) => true,
                None => true,
            };
            if fresh {
                let shape = if evaluated.mesh.face_count() > UV_POLYGONS_UP_TO {
                    None
                } else {
                    UvShape::of(Arc::clone(&evaluated.mesh)).map(Arc::new)
                };
                self.cache.insert(id, shape);
            }
            if let Some(Some(shape)) = self.cache.get(&id) {
                out.push((id, Arc::clone(shape)));
            }
        }
        if self.isolate {
            let mut shown = Vec::new();
            for (id, shape) in out {
                let cut = self.isolated_shape(doc, id, &shape);
                shown.push((id, cut.unwrap_or(shape)));
            }
            return shown;
        }
        out
    }

    /// Why some selected objects aren't drawn, once [`Self::shapes`] has
    /// looked at them.
    fn missing(&self, doc: &Document) -> Missing {
        let mut why = Missing::None;
        for id in shown_objects(doc) {
            if !matches!(self.cache.get(&id), Some(None)) {
                continue;
            }
            let heavy = doc
                .scene()
                .evaluated(id)
                .is_some_and(|e| e.mesh.face_count() > UV_POLYGONS_UP_TO);
            if !heavy {
                return Missing::Uvs;
            }
            why = Missing::TooHeavy;
        }
        why
    }

    /// Where the editor was last drawn.
    pub(crate) fn drawn(&self) -> Option<Rect> {
        self.rect
    }

    /// The name written at its top while painting (decision 0225), as
    /// last drawn.
    #[cfg(test)]
    pub(crate) fn plain_title(&self) -> Option<&str> {
        self.title.as_deref().filter(|_| self.plain)
    }

    /// Where its notes along the bottom were last drawn (decision 0215).
    pub(crate) fn bottom_notes(&self) -> [Option<Rect>; 2] {
        self.notes
    }

    /// Draws the editor and handles the mouse. Selection changes go
    /// straight to the document, as one undo step each, like the
    /// viewport's.
    pub(crate) fn show(&mut self, ui: &mut Ui, doc: &mut Document, cx: &UvContext<'_>) {
        let (full, whole) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let (rect, panel) = self.split_for_history(full);
        let response = if let Some(panel) = panel {
            self.show_history(ui, panel, doc);
            focus::quiet(&whole);
            ui.interact(rect, ui.id().with("uv_editor"), Sense::click_and_drag())
        } else {
            whole
        };
        crate::focus::tell_canvas(&response, tr(UV_EDITOR_LABEL), || {
            self.in_words(doc, cx.mode)
        });
        self.rect = Some(rect);
        self.notes = [None, None];
        self.plain = cx.mode == Mode::Paint;
        self.shown_pass = Some(ui.ctx().cumulative_pass_nr());
        if let Some(at) = ui.ctx().input(|i| i.pointer.hover_pos()) {
            self.last_pointer = Some(at);
        }
        if !self.fitted && rect.width() > 10.0 {
            self.fit(rect, Vec2::ZERO, Vec2::ONE);
            self.fitted = true;
        }
        // Looking at a version: nothing is worked on meanwhile.
        if self.show_comparing(ui, &response, rect, doc, cx.navigation) {
            self.cancel_gizmo(doc);
            self.brush.hover = None;
            return;
        }
        self.keep_square_in(rect, navigation::Arranged::Working(panel.is_some()));
        let shapes = self.shapes(doc);
        self.frame_from_request(rect, &shapes, doc);
        // Ctrl + drag changes the paint brush instead of moving the view.
        if !self.brush_wants(ui, &response) {
            self.navigate(ui, &response, rect, cx.navigation);
        }
        // Measuring takes the left button from the brush, the gizmo and
        // selecting.
        let measuring = self.drag.is_none() && self.use_measure(ui, &response, rect, doc);
        let painting = self.brush.shown.is_some() && !measuring;
        if painting {
            self.use_brush(ui, &response, rect);
        } else {
            self.brush.hover = None;
        }
        let lit = if measuring || painting {
            None
        } else {
            self.use_gizmo(ui, &response, rect, doc, cx)
        };
        marks::set_contrast(ui.ctx(), cx.high_contrast);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::UV_BACKGROUND);
        let (image, dim) = match cx.painted {
            Some(textures) => (
                self.painted_texture(ui.ctx(), doc, textures, cx.channel),
                false,
            ),
            None => match cx.picture {
                Some((picture, mip)) => (Some(self.picture_texture(ui.ctx(), picture, mip)), false),
                None => (
                    cx.grid.map(|colors| self.grid_texture(ui.ctx(), colors)),
                    true,
                ),
            },
        };
        self.on_paint = cx.painted.is_some() && image.is_some();
        self.on_image = image.is_some();
        let repeats = self.on_paint && self.plain && self.shows_tiling(doc);
        if repeats != std::mem::replace(&mut self.tiling, repeats) {
            // All of what now shows, or the one square again.
            let more = if repeats { 0.3 } else { 0.0 };
            self.fit(rect, Vec2::splat(-more), Vec2::splat(1.0 + more));
        }
        if let Some(image) = image.filter(|_| repeats) {
            self.paint_copies(&painter, rect, image);
        }
        self.paint_square(&painter, rect, doc.scene().texture().size, image, dim);
        self.paint_trim(&painter, rect, doc.scene().trim());
        let accent = theme::accent(ui.ctx()).colors();
        let kind = element_kind(cx.mode);
        let own = response
            .hover_pos()
            .filter(|_| self.drag.is_none() && kind.is_some())
            .and_then(|at| self.pick(rect, &shapes, at, cx.mode));
        self.under_mouse = own.map(|h| (h.id, h.element));
        // What the viewport has under the mouse lights up here too.
        let hover = own.or_else(|| {
            let (id, element) = cx.outside_hover?;
            (response.hover_pos().is_none() && Some(element.kind()) == kind)
                .then_some(Hit { id, element })
        });
        let missing = self.missing(doc);
        let view = self.view(rect);
        let is_shown = |id| shapes.iter().any(|(shown, _)| *shown == id);
        self.lines.keep_only(is_shown);
        self.tints.keep_only(is_shown);
        let warnings = self.warnings(doc, &shapes, cx.texture_groups);
        for (id, shape) in &shapes {
            if let Some(w) = warnings.get(id) {
                self.paint_warnings(&painter, view, *id, shape, w);
            }
        }
        // Texels per screen pixel under the UVs (decision 0247).
        if let Some(player) = cx.player {
            let size = doc.scene().texture().size;
            for (id, shape) in &shapes {
                if let Some(seen) = player.get(id) {
                    self.paint_player(&painter, rect, shape, seen, size);
                }
            }
        }
        let mut polygons = 0;
        let mut islands = 0;
        for (id, shape) in &shapes {
            polygons += shape.polygons.len();
            islands += shape.islands.len();
            let selected = self.selected(doc, *id);
            self.paint_shape(
                &painter,
                view,
                *id,
                shape,
                &selected,
                kind,
                hover.filter(|h| h.id == *id).map(|h| h.element),
                accent.fill,
                accent.light,
                cx.mode,
                cx.stretch,
                cx.high_contrast,
            );
        }
        if self.plain {
            self.paint_seams(&painter, rect);
        }
        if let Some((centre, lit)) = lit {
            gizmo::paint(&painter, self.to_screen(rect, centre), cx.tool, lit);
        }
        // Your own pivot point, while chosen (decision 0237).
        if self.pivot == placing::UvPivot::Own
            && let Some(at) = self.own_pivot
        {
            let p = self.to_screen(rect, at);
            let stroke = Stroke::new(1.5, accent.light);
            let mut marks = Marks::new(ui.ctx());
            for arm in [vec2(6.0, 0.0), vec2(0.0, 6.0)] {
                marks.line(vec![p - arm, p + arm], stroke);
            }
            marks.circle(p, 3.5, stroke);
            marks.paint(&painter);
        }
        if self.numbers {
            for (_, shape) in &shapes {
                self.paint_numbers(&painter, rect, shape, doc.scene().texture());
            }
        }
        self.paint_measure(&painter, rect, doc.scene().texture());
        if let Some(text) = checking::warning_text(checking::WarningCounts::of(
            warnings.values().map(Arc::as_ref),
        )) {
            // Below the brush bar and the name while painting, where it lay
            // under the bar.
            let down = if self.plain {
                let name = rect.left_top() + vec2(10.0, painting::NAME_TOP);
                crate::paint_bar::below(ui.ctx(), name, rect.width()) - rect.top() + 20.0
            } else {
                10.0
            };
            marks::words(
                &painter,
                rect.right_top() + vec2(-10.0, down),
                Align2::RIGHT_TOP,
                text,
                FontId::proportional(12.0),
                theme::UV_WARNING_TEXT,
            );
        }
        if !measuring && !painting {
            self.select(ui, &response, rect, &shapes, doc, cx);
        }
        if painting {
            self.paint_brush(ui, rect, &response);
        }
        if let Some(EditorDrag::Box { from, .. }) = self.drag
            && let Some(now) = ui.input(|i| i.pointer.latest_pos())
        {
            let area = Rect::from_two_pos(from, now);
            let mut marks = Marks::new(ui.ctx());
            let fill = accent.fill.gamma_multiply(0.12);
            marks.area(area.shrink(0.5), fill, Stroke::new(1.0, accent.light));
            marks.paint(&painter);
        }
        // What is shown, bottom left; a hint when nothing is.
        // With the stretch view, what is wrong with the polygon under the
        // mouse (or how many are off), above the other notes, wrapped.
        // Otherwise, what the piece under the mouse keeps (decision 0248).
        let intent_note = || {
            let Hit {
                id,
                element: Element::Polygon(face),
            } = hover?
            else {
                return None;
            };
            let (_, shape) = shapes.iter().find(|(i, _)| *i == id)?;
            let piece = shape.island_of_face(face)?;
            crate::workbench::intent_words(
                mesh::uv_intents::piece_intent(&shape.mesh, piece),
                doc.scene().texture(),
            )
        };
        let note = if cx.stretch {
            stretch_note(&shapes, hover)
        } else {
            intent_note()
        };
        if let Some(text) = note {
            let galley = painter.layout(
                text,
                FontId::proportional(12.0),
                theme::TEXT,
                (rect.width() - 20.0).max(50.0),
            );
            let at = rect.left_bottom() + vec2(10.0, -28.0 - galley.size().y);
            let behind = Rect::from_min_size(at, galley.size()).expand(4.0);
            painter.rect_filled(behind, 3.0, theme::UV_BACKGROUND.gamma_multiply(0.92));
            painter.galley(at, galley, theme::TEXT);
        }
        if self.plain {
            self.paint_name(&painter, rect, doc, &shapes, missing);
        } else {
            let note = if shapes.is_empty() && missing == Missing::None {
                tr("Select an object to see its UVs.").to_string()
            } else if missing == Missing::Uvs {
                if shapes.is_empty() {
                    tr("The selected objects have no UVs: UV → Lay out → Unwrap makes some.")
                        .to_string()
                } else {
                    tr("Some selected objects have no UVs: UV → Lay out → Unwrap makes some.")
                        .to_string()
                }
            } else if missing == Missing::TooHeavy {
                crate::trf!(
                    "Some selected objects have more than {} polygons: their UVs aren't drawn.",
                    UV_POLYGONS_UP_TO
                )
            } else {
                let hint = match cx.mode {
                    Mode::Model | Mode::Object => tr(" · press 1, 2, 3 or pick UV mode to select"),
                    _ => "",
                };
                crate::trf!(
                    "{} {} · {} {}{}",
                    islands,
                    if islands == 1 {
                        tr("piece")
                    } else {
                        tr("pieces")
                    },
                    polygons,
                    if polygons == 1 {
                        tr("polygon")
                    } else {
                        tr("polygons")
                    },
                    hint
                )
            };
            // Drawn after the texture's note on the right, in the room that
            // leaves (wrapping onto more lines rather than running under it).
            let left_note = note;
            // The texture, and the texel density shown (of the selected
            // polygons, or of everything shown), bottom right.
            let texture = doc.scene().texture();
            let mut flat = 0.0;
            let mut real = 0.0;
            let mut chosen = 0;
            for (id, shape) in &shapes {
                let selected = self.selected(doc, *id);
                for ((face, _), (f, r)) in shape.polygons.iter().zip(&shape.areas) {
                    if kind == Some(ElementKind::Polygons)
                        && selected.contains(Element::Polygon(*face))
                    {
                        if chosen == 0 {
                            flat = 0.0;
                            real = 0.0;
                        }
                        chosen += 1;
                        flat += f;
                        real += r;
                    } else if chosen == 0 {
                        flat += f;
                        real += r;
                    }
                }
            }
            let density = (flat > 1e-20 && real > 1e-20)
                .then(|| texture.pixels_per_metre((flat / real).sqrt()));
            let text = density_text(texture, density, chosen > 0);
            self.notes[1] = Some(marks::words(
                &painter,
                rect.right_bottom() + vec2(-10.0, -10.0),
                Align2::RIGHT_BOTTOM,
                text,
                FontId::proportional(12.0),
                theme::TEXT_WEAK,
            ));
            let room = self.notes[1].map_or(rect.right() - 10.0, |r| r.left() - 16.0)
                - (rect.left() + 10.0);
            let galley = painter.layout(
                left_note,
                FontId::proportional(12.0),
                theme::TEXT_WEAK,
                room.max(60.0),
            );
            let at = rect.left_bottom() + vec2(10.0, -10.0 - galley.size().y);
            let behind = Rect::from_min_size(at, galley.size());
            self.notes[0] = Some(behind);
            // On a ground of its own: the square's corner may lie under it.
            painter.rect_filled(
                behind.expand(4.0),
                3.0,
                theme::UV_BACKGROUND.gamma_multiply(0.92),
            );
            painter.galley(at, galley, theme::TEXT_WEAK);
        }
        // Why what the mouse points at is there (decision 0116), on top.
        self.pointed = None;
        if self.explain
            && self.drag.is_none()
            && let Some(at) = response.hover_pos()
        {
            let pointed = self.point_at(rect, &shapes, at);
            if let Some(pointed) = pointed
                && let Some(text) = self.explanation(&pointed, &shapes, doc, &warnings, cx.explain)
            {
                self.pointed = Some((pointed, text));
                self.paint_explanation(&painter, rect, &shapes, at);
            }
        }
    }

    /// The gizmo: starts, follows, ends and cancels its drags. Returns
    /// where to draw it (in UVs) and which handle to light, when it shows.
    fn use_gizmo(
        &mut self,
        ui: &Ui,
        response: &Response,
        rect: Rect,
        doc: &mut Document,
        cx: &UvContext<'_>,
    ) -> Option<(Vec2, Option<gizmo::UvHandle>)> {
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.pressed_on_gizmo = false;
        }
        if !gizmo::has_gizmo(cx.tool) || element_kind(cx.mode).is_none() {
            self.cancel_gizmo(doc);
            return None;
        }
        let snap_now = |ui: &Ui| {
            cx.snap
                .active(ui.input(|i| i.modifiers.command))
                .then_some(&cx.snap)
        };
        if let Some(mut drag) = self.gizmo.take() {
            let (right, left_down, at, fine) = ui.input(|i| {
                (
                    i.pointer.secondary_pressed(),
                    i.pointer.primary_down(),
                    i.pointer.latest_pos(),
                    i.modifiers.shift,
                )
            });
            if right {
                drag.cancel(doc);
                self.drag = None;
                return None;
            }
            let snap = snap_now(ui);
            if let Some(at) = at {
                let centre = self.to_screen(rect, drag.pivot);
                drag.follow(at, centre, self.zoom, fine);
                if !drag.show(doc, snap) {
                    // Something else changed the scene meanwhile: keep it
                    // all, and stop.
                    self.drag = None;
                    return None;
                }
            }
            let shown = (drag.pivot_now(snap), Some(drag.handle));
            if left_down {
                self.gizmo = Some(drag);
            } else {
                self.drag = None;
            }
            return Some(shown);
        }
        let (targets, bounds) = gizmo::uv_targets_with(doc, cx.mode, self.own.as_ref());
        let (min, max) = bounds?;
        let centre = self.pivot.spot(min, max, self.own_pivot);
        let on_screen = self.to_screen(rect, centre);
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.pressed_on_gizmo = ui.input(|i| i.pointer.press_origin()).is_some_and(|at| {
                rect.contains(at) && gizmo::hit(on_screen, cx.tool, at).is_some()
            });
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && self.drag.is_none()
            && let Some(from) = ui.input(|i| i.pointer.press_origin())
            && let Some(handle) = gizmo::hit(on_screen, cx.tool, from)
        {
            self.sessions += 1;
            let key = gizmo::UV_GIZMO_KEY | self.sessions;
            let (moving, points, segments) = placing::gather(doc, &targets);
            let rows = doc
                .scene()
                .trim()
                .rows
                .iter()
                .flat_map(|r| [r.bottom, r.top])
                .collect();
            let snapping = placing::UvSnapping {
                settings: self.snap_to,
                pixels: doc.scene().texture().size,
                reach: placing::SNAP_REACH / self.zoom.max(1e-3),
                moving,
                points,
                segments,
                rows,
            };
            let pieces = if self.pivot == placing::UvPivot::EachPiece {
                placing::per_piece(doc, &targets)
            } else {
                Vec::new()
            };
            let mut drag = gizmo::GizmoDrag::new(handle, centre, targets, from, key)
                .with_snapping(snapping)
                .with_pieces(pieces);
            if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                drag.follow(at, on_screen, self.zoom, ui.input(|i| i.modifiers.shift));
                drag.show(doc, snap_now(ui));
            }
            self.drag = Some(EditorDrag::Gizmo);
            let shown = (drag.pivot_now(snap_now(ui)), Some(handle));
            self.gizmo = Some(drag);
            return Some(shown);
        }
        let hover = response
            .hover_pos()
            .filter(|_| self.drag.is_none())
            .and_then(|at| gizmo::hit(on_screen, cx.tool, at));
        Some((centre, hover))
    }
}

#[cfg(test)]
mod tests;
