//! What the viewport asks of the renderer: the view to draw
//! ([`ViewportView`]), the question about what is under the mouse and its
//! answer, and the [`ViewportRenderer`] trait itself, with [`NoRenderer`]
//! for when nothing can be drawn.

use super::options::{GridDetail, Shading, Surface};
use crate::drawing::{ComponentOverlay, SceneDrawing};
use crate::text::tr;
use glam::{Mat4, Vec3};
use scene::ObjectId;
use std::sync::Arc;

/// What a renderer needs to draw one viewport frame.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewportView {
    /// Which of the four views this is (0 to 3), so a renderer can keep a
    /// separate image for each.
    pub slot: usize,
    /// Size of the image to draw, in physical pixels.
    pub size_px: [u32; 2],
    /// World-to-screen transform.
    pub view_projection: Mat4,
    /// Where the camera is.
    pub camera_position: Vec3,
    /// The point the camera looks at; the grid is drawn around it.
    pub focus: Vec3,
    /// For a flat (orthographic) view, the height it shows in centimetres;
    /// `None` for perspective.
    pub flat_height: Option<f32>,
    /// The plane the grid lies in, as two directions across it.
    pub grid_plane: [Vec3; 2],
    /// The sky straight up, sRGB 0 to 1.
    pub sky_top: [f32; 3],
    /// The sky at the horizon, sRGB 0 to 1.
    pub sky_horizon: [f32; 3],
    /// The ground just below the horizon, sRGB 0 to 1.
    pub ground: [f32; 3],
    /// How detailed the grid is.
    pub grid_detail: GridDetail,
    /// The scene's objects to draw.
    pub scene: Arc<SceneDrawing>,
    /// The colour selected objects are outlined in (the accent colour),
    /// sRGB 0 to 1.
    pub selection_color: [f32; 3],
    /// The numbered checker's two colours (decision 0107), from the
    /// accent colour: the top left cell's and the bottom right's, sRGB.
    pub grid_colors: [[u8; 3]; 2],
    /// Whether each object's numbered checker is in colours of its own
    /// (decision 0243).
    pub checker_per_object: bool,
    /// The texture picture of your own, if one is chosen (decision 0244),
    /// and the mip level to show it at.
    pub picture: Option<Arc<super::Picture>>,
    /// See `picture`.
    pub mip_level: u32,
    /// What to draw over the edited objects in the Points, Edges and
    /// Polygons modes.
    pub overlay: Arc<ComponentOverlay>,
    /// How shapes are drawn.
    pub shading: Shading,
    /// Whether edges are drawn over the surfaces (decision 0220); with
    /// them off, selected objects are outlined instead.
    pub show_edges: bool,
    /// Whether the grid and the ground's axis lines are drawn: always,
    /// except while painting unless asked for (decision 0223).
    pub show_grid: bool,
    /// Whether ridges are brightened and creases darkened (Cavity).
    pub cavity: bool,
    /// Whether surfaces are softly darkened where they meet and in deep
    /// folds (Soft corners, decision 0316).
    pub soft_corners: bool,
    /// What the shapes' surfaces show.
    pub surface: Surface,
    /// Sculpt mode's matcap (decision 0304), drawn on every surface in
    /// place of `surface`; `None` outside Sculpt mode or with its Lit look.
    pub matcap: Option<u8>,
    /// How painted surfaces are lit and shown (decision 0198).
    pub paint_preview: super::PaintPreview,
    /// How far the light is turned, in degrees: the realistic preview's
    /// sun (decision 0207), and in the Material mode's preview the Lit and
    /// Toon key light too (decision 0291).
    pub light_turn: f32,
    /// What surrounds the model in the realistic preview.
    pub environment: super::Environment,
    /// The realistic preview's exposure, in stops.
    pub exposure: f32,
    /// How many of the image's pixels make one point (decision 0221): the
    /// screen's scale (2 on a screen set to 200%), less for the player
    /// view's smaller image. Lines and points are this many pixels per
    /// point wide, so they look the same on any screen.
    pub pixels_per_point: f32,
    /// Whether the selection is drawn larger still, rims wider (Settings →
    /// Interface → High contrast; decision 0126).
    pub high_contrast: bool,
    /// How smooth edges are drawn (Settings → Viewport → Smoothing,
    /// decision 0316).
    pub smoothing: super::Smoothing,
    /// The viewport look (decision 0230): lights, grid and backdrop; the
    /// backdrop's colours are also in `sky_top`, `sky_horizon` and
    /// `ground`.
    pub look: super::SceneLook,
    /// Whether selected objects are outlined (decision 0220). Not on the
    /// Paint page, where the outline would sit over the painting.
    pub outline_selection: bool,
}

impl ViewportView {
    /// Whether `other` would draw exactly the same picture: the same scene
    /// and overlay (the same shared drawing, not merely equal: comparing
    /// their contents would cost more than drawing) and every setting the
    /// same. A renderer may then show its last picture again instead of
    /// drawing it anew, which matters now that the Paint page asks for a
    /// frame at the screen's pace (decision 0231).
    pub fn same_picture(&self, other: &ViewportView) -> bool {
        // Every field named, so a new one can't be forgotten here.
        let ViewportView {
            slot,
            size_px,
            view_projection,
            camera_position,
            focus,
            flat_height,
            grid_plane,
            sky_top,
            sky_horizon,
            ground,
            grid_detail,
            scene,
            selection_color,
            grid_colors,
            checker_per_object,
            picture,
            mip_level,
            overlay,
            shading,
            show_edges,
            show_grid,
            cavity,
            soft_corners,
            surface,
            matcap,
            paint_preview,
            light_turn,
            environment,
            exposure,
            pixels_per_point,
            high_contrast,
            smoothing,
            look,
            outline_selection,
        } = self;
        Arc::ptr_eq(scene, &other.scene)
            && Arc::ptr_eq(overlay, &other.overlay)
            && *slot == other.slot
            && *size_px == other.size_px
            && *view_projection == other.view_projection
            && *camera_position == other.camera_position
            && *focus == other.focus
            && *flat_height == other.flat_height
            && *grid_plane == other.grid_plane
            && *sky_top == other.sky_top
            && *sky_horizon == other.sky_horizon
            && *ground == other.ground
            && *grid_detail == other.grid_detail
            && *selection_color == other.selection_color
            && *grid_colors == other.grid_colors
            && *checker_per_object == other.checker_per_object
            && match (picture, &other.picture) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && *mip_level == other.mip_level
            && *shading == other.shading
            && *show_edges == other.show_edges
            && *show_grid == other.show_grid
            && *cavity == other.cavity
            && *soft_corners == other.soft_corners
            && *surface == other.surface
            && *matcap == other.matcap
            && *paint_preview == other.paint_preview
            && *light_turn == other.light_turn
            && *environment == other.environment
            && *exposure == other.exposure
            && *pixels_per_point == other.pixels_per_point
            && *high_contrast == other.high_contrast
            && *smoothing == other.smoothing
            && *look == other.look
            && *outline_selection == other.outline_selection
    }

    /// Whether `other` would draw exactly the same surfaces: everything
    /// but what lies over them. Only the overlay (what is selected or
    /// under the mouse in the Points, Edges and Polygons modes) and the
    /// Edges switch may differ. A renderer may then put the surfaces it
    /// kept from its last frame back and draw only the grid, edges, dots
    /// and overlay over them, which is what makes hovering over a heavy
    /// shape quick ([decision 0316](../../../../docs/decisions/0316-viewport-overhaul-plan.md)).
    ///
    /// Anything else that differs (the camera, the size, the look, the
    /// scene, a colour, a switch) means the surfaces must be drawn
    /// again: a kept picture must never be shown stale. A field added to
    /// [`ViewportView`] has to be named here before this compiles; it
    /// belongs with the surfaces unless it is certain that no surface,
    /// backdrop, cavity or outline shows it.
    pub fn same_surfaces(&self, other: &ViewportView) -> bool {
        // Every field named, so a new one can't be forgotten here.
        let ViewportView {
            slot,
            size_px,
            view_projection,
            camera_position,
            focus,
            flat_height,
            grid_plane,
            sky_top,
            sky_horizon,
            ground,
            grid_detail,
            scene,
            selection_color,
            grid_colors,
            checker_per_object,
            picture,
            mip_level,
            // Drawn over the surfaces.
            overlay: _,
            shading,
            // Edges are drawn over the surfaces.
            show_edges: _,
            show_grid,
            cavity,
            soft_corners,
            surface,
            matcap,
            paint_preview,
            light_turn,
            environment,
            exposure,
            pixels_per_point,
            high_contrast,
            smoothing,
            look,
            outline_selection,
        } = self;
        Arc::ptr_eq(scene, &other.scene)
            && *slot == other.slot
            && *size_px == other.size_px
            && *view_projection == other.view_projection
            && *camera_position == other.camera_position
            && *focus == other.focus
            && *flat_height == other.flat_height
            && *grid_plane == other.grid_plane
            && *sky_top == other.sky_top
            && *sky_horizon == other.sky_horizon
            && *ground == other.ground
            && *grid_detail == other.grid_detail
            && *selection_color == other.selection_color
            && *grid_colors == other.grid_colors
            && *checker_per_object == other.checker_per_object
            && match (picture, &other.picture) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && *mip_level == other.mip_level
            && *shading == other.shading
            && *show_grid == other.show_grid
            && *cavity == other.cavity
            && *soft_corners == other.soft_corners
            && *surface == other.surface
            && *matcap == other.matcap
            && *paint_preview == other.paint_preview
            && *light_turn == other.light_turn
            && *environment == other.environment
            && *exposure == other.exposure
            && *pixels_per_point == other.pixels_per_point
            && *high_contrast == other.high_contrast
            && *smoothing == other.smoothing
            && *look == other.look
            && *outline_selection == other.outline_selection
    }
}

/// A question for the renderer: what is under this pixel of the image?
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickAsk {
    /// The camera's world-to-screen transform for the image.
    pub view_projection: Mat4,
    /// The pixel, in physical pixels from the image's top-left corner.
    pub pixel: [f32; 2],
    /// The image's size in physical pixels.
    pub size_px: [u32; 2],
    /// Which of the views is asked about ([`ViewportView::slot`]).
    pub slot: usize,
}

/// What the renderer found under a pixel it was asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picked {
    /// The pixel that was asked about, in physical pixels.
    pub pixel: [f32; 2],
    /// The surface point there, or `None` for the background.
    pub point: Option<Vec3>,
}

/// The renderer's reply about picking, each frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PickReply {
    /// An answer that has arrived since the last frame, if any.
    pub answer: Option<Picked>,
    /// Whether a question is still waiting for its answer (so the
    /// interface should draw another frame soon to collect it).
    pub waiting: bool,
}

/// Draws viewport images. The app implements this with the GPU; tests and
/// machines without a usable GPU use [`NoRenderer`].
pub trait ViewportRenderer {
    /// Draws a frame and returns the egui texture showing it, or a
    /// plain-language reason why it could not.
    fn render(&mut self, view: &ViewportView) -> Result<egui::TextureId, String>;

    /// Draws a picture for the Material mode's preview (decision 0260):
    /// the same drawing as a view's, but kept apart from the views', with
    /// its own shapes and textures, so the preview's ball never disturbs
    /// what the views have on the graphics card. `view.slot` 0 is the
    /// material shown, 1 the one compared with it (decision 0291): each
    /// has its own picture and textures, so showing both never uploads
    /// one over the other. A renderer that can't answers why (the
    /// standard).
    fn render_preview(&mut self, view: &ViewportView) -> Result<egui::TextureId, String> {
        let _ = view;
        Err(tr("no graphics device").to_string())
    }

    /// Hands over any answer that has arrived about the point under the
    /// mouse, and asks about `ask`'s pixel if given. Never waits. A renderer
    /// that cannot pick answers nothing (the standard).
    fn pick(&mut self, ask: Option<PickAsk>) -> PickReply {
        let _ = ask;
        PickReply::default()
    }

    /// Whether a heavy shape is still being made ready to draw in the
    /// background (the viewport says so, and keeps drawing until it is).
    fn preparing(&self) -> bool {
        false
    }

    /// Whether it has quiet work of its own under way that another
    /// frame soon would move along, with nothing to tell the user (a
    /// heavy shape's simplified copy for drawing it from afar,
    /// [decision 0316](../../../../docs/decisions/0316-viewport-overhaul-plan.md)):
    /// the viewport then asks for a frame a little later, and shows
    /// nothing.
    fn working_quietly(&self) -> bool {
        false
    }

    /// What of the last frame's scene was too big for the graphics card,
    /// drawn simpler or left out: the status bar says so. Nothing is (the
    /// standard).
    fn too_big(&self) -> TooBig {
        TooBig::default()
    }

    /// Its tab is going to sleep ([decision 0267](../../../../docs/decisions/0267-sleeping-tabs.md)):
    /// lets go of what it holds for drawing the scene (meshes and
    /// textures on the graphics card, the views' images, background work
    /// on shapes) and says how much was freed. The next frame it draws
    /// uploads the scene again. A renderer that holds nothing frees
    /// nothing (the standard).
    fn sleep(&mut self) -> MemoryFreed {
        MemoryFreed::default()
    }
}

/// What a graphics card had no room for ([`ViewportRenderer::too_big`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TooBig {
    /// Shapes with something simpler drawn in their place.
    pub shapes: Vec<ObjectId>,
    /// Shapes drawn without their cartoon outline.
    pub outlines: Vec<ObjectId>,
    /// Whether some of what is selected or marked isn't shown.
    pub marks: bool,
    /// Shapes that couldn't be made ready to draw because something in
    /// the app went wrong, not because they are big.
    pub faulty: Vec<ObjectId>,
}

/// Memory let go of when a tab went to sleep (decision 0267), in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemoryFreed {
    /// On the graphics card.
    pub gpu: u64,
    /// In the computer's memory.
    pub cpu: u64,
}

impl MemoryFreed {
    /// Both added up.
    pub fn total(self) -> u64 {
        self.gpu.saturating_add(self.cpu)
    }
}

impl std::ops::Add for MemoryFreed {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            gpu: self.gpu.saturating_add(other.gpu),
            cpu: self.cpu.saturating_add(other.cpu),
        }
    }
}

/// A renderer that never draws, with a reason to show instead.
#[derive(Debug, Clone)]
pub struct NoRenderer {
    /// Why there is no 3D view.
    pub reason: String,
}

impl Default for NoRenderer {
    fn default() -> Self {
        Self {
            reason: tr("no graphics device").to_string(),
        }
    }
}

impl ViewportRenderer for NoRenderer {
    fn render(&mut self, _view: &ViewportView) -> Result<egui::TextureId, String> {
        Err(self.reason.clone())
    }

    fn render_preview(&mut self, _view: &ViewportView) -> Result<egui::TextureId, String> {
        Err(self.reason.clone())
    }
}
