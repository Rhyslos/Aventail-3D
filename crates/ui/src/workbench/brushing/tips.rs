//! The brush's form while painting ([decision 0349](../../../../../docs/decisions/0349-better-brushes.md)):
//! the picture its tip is, which way it lies under the mouse before a
//! stroke has a way, its outline for the cursor, and turning it.

use super::super::Workbench;
use crate::attributes::{BrushSettings, PaintTool};
use crate::text::tr;
use crate::viewport::BrushShape;
use fileio::preset::TipRef;
use glam::Vec2;
use paint::{Brush, Tip, TipPicture, Turns};
use std::sync::Arc;

/// Said when a round brush is turned: nothing would show.
const TURNS_THE_SAME: &str = crate::text!(
    "This brush is round, so turning it changes nothing. Lower its Roundness in the Paint tab, or \
     take the Flat brush or a picture from the shelf."
);

/// Said when the picture a brush was kept with isn't in the library.
const PICTURE_GONE: &str = crate::text!(
    "The picture this brush paints with isn't among your own any more, so it paints round. \
     Choose another on the shelf's Tips tab."
);

/// Which way the mouse goes over the views, for the brush's outline.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::workbench) struct Heading {
    /// Where it was when its way was last told.
    last: Option<Vec2>,
    way: Vec2,
}

/// The mouse goes this far, in points, before it has another way.
const HEADS: f32 = 6.0;

impl Heading {
    /// On to `at`, in points.
    fn go(&mut self, at: Vec2) {
        let last = *self.last.get_or_insert(at);
        let by = at - last;
        // (A jump is the mouse coming in from elsewhere.)
        if by.length() > 400.0 {
            self.last = Some(at);
        } else if by.length() >= HEADS {
            self.last = Some(at);
            let way = by.normalize_or_zero();
            self.way = (self.way * 0.35 + way).normalize_or(way);
        }
    }

    /// Its way on screen: up until the mouse has gone anywhere.
    fn way(&self) -> Vec2 {
        self.way.normalize_or(-Vec2::Y)
    }
}

impl BrushSettings {
    /// The brush with nothing about it that only a brush stroke has: for
    /// the fill tools.
    pub(crate) fn filling(&self) -> Brush {
        Brush {
            hardness: 1.0,
            flow: 1.0,
            tip: match self.brush.tip {
                Tip::Square | Tip::Picture => Tip::Round,
                tip => tip,
            },
            form: Default::default(),
            ..self.brush
        }
    }

    /// Paints with `picture` as the tip from now on. Coming from a tip that
    /// isn't a picture, its dabs are laid apart and whole, so that the
    /// picture shows and doesn't run together into a line.
    pub(crate) fn take_picture(&mut self, picture: TipRef) {
        if self.brush.tip != Tip::Picture {
            self.brush.tip = Tip::Picture;
            self.brush.spacing = self.brush.spacing.max(0.6);
            self.brush.hardness = 1.0;
        }
        // Cloth is woven band by band, each right after the last.
        if picture == TipRef::Made(sculpt::alpha::Made::Weave.index()) {
            self.brush.spacing = 0.25;
        }
        // Cloth, rivets and stones don't grow from a stroke.
        let made = match picture {
            TipRef::Made(made) => sculpt::alpha::Made::from_index(made),
            TipRef::Own(_) => None,
        };
        if made.is_some_and(|m| paint::own_foot(m).is_none()) {
            self.brush.form.grow = None;
        }
        self.picture = Some(picture);
        self.tool = PaintTool::Brush;
    }
}

impl Workbench {
    /// Reads the person's own pictures, once: Paint and Sculpt mode share
    /// them.
    pub(in crate::workbench) fn read_alphas(&mut self) {
        if self.attributes.sculpt.own_alphas.is_none() {
            self.read_alpha_library();
        }
    }

    /// The picture of the brush's tip, ready to paint with, if it is one.
    pub(in crate::workbench) fn tip_picture(&mut self) -> Option<Arc<TipPicture>> {
        if self.attributes.brush.brush.tip != Tip::Picture {
            return None;
        }
        // (Chosen from the list of shapes, with no picture yet: a leaf.)
        let wanted = *self
            .attributes
            .brush
            .picture
            .get_or_insert(TipRef::Made(sculpt::alpha::Made::Leaf.index()));
        if let Some(kept) = &self.attributes.tip_picture
            && TipRef::of(kept.alpha()) == wanted
        {
            return Some(Arc::clone(kept));
        }
        self.read_alphas();
        let own = self.attributes.sculpt.own_alphas.iter().flatten();
        let found = wanted.find(own).map(|a| Arc::new(TipPicture::new(a)));
        self.attributes.tip_picture.clone_from(&found);
        if found.is_none() {
            self.note = Some(tr(PICTURE_GONE).to_string());
        }
        found
    }

    /// Follows the mouse over the views, and shows the brush's shape there.
    pub(super) fn update_brush_shape(&mut self) {
        let turning = self.viewport.adjusting_brush() || self.uv_editor.adjusting_brush();
        if !turning {
            let hover = self.uv_editor.brush_hover();
            if let Some(pointer) = self.viewport.pointer() {
                self.brushing.heading.go(pointer.at);
            } else if let Some(p) = hover {
                // (Up on the texture is up on screen.)
                self.brushing
                    .heading
                    .go(Vec2::new(p.uv.x, -p.uv.y) * p.zoom);
            }
        }
        let picture = self.tip_picture();
        let settings = self.attributes.brush;
        let on_vertices = settings.paint_on == crate::attributes::PaintOn::VertexColours;
        let angle = self.way_on_screen(&settings.brush).to_angle();
        let shape = BrushShape::of(&settings.brush, angle, picture.as_deref())
            .filter(|_| !on_vertices && settings.tool == PaintTool::Brush);
        let brush = &settings.brush;
        let angle = brush.growing().map_or(brush.form.angle, |g| g.lean);
        self.viewport.set_brush_shape(shape.clone(), angle);
        self.uv_editor.set_brush_shape(shape, angle);
    }

    /// Which way `brush` lies on screen where the mouse is, before a stroke
    /// tells.
    pub(in crate::workbench) fn way_on_screen(&self, brush: &Brush) -> Vec2 {
        if brush.turns() == Turns::Fixed {
            Vec2::X
        } else {
            self.brushing.heading.way()
        }
    }

    /// A Ctrl + drag's change to the brush: its size times the first, the
    /// second and third added to its hardness and flow, and turned by the
    /// fourth, in degrees.
    pub(in crate::workbench) fn adjust_brush(
        &mut self,
        (size, hardness, flow, turn): (f32, f32, f32, f32),
    ) {
        let settings = &mut self.attributes.brush;
        settings.scale_size(size);
        settings.brush.hardness += hardness;
        settings.brush.flow += flow;
        if turn != 0.0 {
            let grows = settings.brush.growing().is_some();
            if let Some(grow) = settings.brush.form.grow.as_mut().filter(|_| grows) {
                // What it turns is how far they lean.
                grow.lean += turn;
            } else if settings.brush.is_round() {
                self.note = Some(tr(TURNS_THE_SAME).to_string());
            } else {
                settings.brush.form.angle =
                    paint::form::turned_to(settings.brush.form.angle + turn);
            }
        }
        settings.brush = settings.brush.clamped();
    }
}
