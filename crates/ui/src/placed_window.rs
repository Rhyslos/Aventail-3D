//! A window one can move and make larger
//! ([decision 0364](../../../docs/decisions/0364-the-settings-window.md)):
//! by its title, and by its edges and lower corners. It comes back where it
//! was left, always whole inside the app's window, however small that has
//! become or large the interface is.
//!
//! The Settings window is the first of the kind. The others ([`Dialog`]) sit
//! in the middle and are as large as what they hold.
//!
//! [`Dialog`]: crate::dialog::Dialog

use crate::theme;
use egui::{
    Context, CornerRadius, CursorIcon, Frame, Id, LayerId, Margin, Pos2, Rect, Sense, Stroke, Ui,
    Vec2, pos2, vec2,
};

/// How tall the title bar is, by which it is moved.
pub(crate) const TITLE_HEIGHT: f32 = 52.0;
/// The room left between it and the app window's edges, at least.
const AIR: f32 = 8.0;
/// How near an edge the mouse takes hold of it.
const EDGE: f32 = 6.0;

/// How such a window is.
pub(crate) struct PlacedWindow {
    pub(crate) id: Id,
    /// What it is called, for screen readers: its title is drawn by what
    /// is in it.
    pub(crate) title: String,
    /// Its size until a person chooses another.
    pub(crate) standard: Vec2,
    /// The least it is made, where the app's window has room for that.
    pub(crate) least: Vec2,
    /// How much of it is seen: 1, or less while something behind it is
    /// being changed with it.
    pub(crate) opacity: f32,
}

/// What came of drawing one.
pub(crate) struct WasPlaced {
    /// Where it is now.
    pub(crate) rect: Rect,
    pub(crate) layer: LayerId,
    /// Whether the person has just let go of it, somewhere new.
    pub(crate) let_go: bool,
}

/// Where a window left at `place` is shown on `screen`: as it was, or as
/// much smaller and further in as it takes to be whole. Without a place, to
/// the right of the middle, so what lies behind stays in sight.
pub(crate) fn fitted(place: Option<Rect>, standard: Vec2, least: Vec2, screen: Rect) -> Rect {
    let room = screen.shrink(AIR);
    let sound = place.filter(|r| r.is_finite() && r.width() > 0.0 && r.height() > 0.0);
    let most = room.size().max(vec2(1.0, 1.0));
    // (In a small app window, narrower than it could be: something of the
    // view stays in sight.)
    let first = vec2(standard.x.min(room.width() * 0.78), standard.y);
    let size = sound.map_or(first, |r| r.size()).max(least).min(most);
    let at = sound.map_or_else(
        || {
            let middle = room.center() - size / 2.0;
            pos2(middle.x + room.width() * 0.12, middle.y)
        },
        |r| r.min,
    );
    let last = room.max - size;
    let at = pos2(
        at.x.min(last.x).max(room.min.x),
        at.y.min(last.y).max(room.min.y),
    );
    Rect::from_min_size(at, size)
}

/// `rect` with its edges on the sides `(x, y)` (-1, 0 or 1) pulled by `by`,
/// no smaller than `least`.
fn pulled(rect: Rect, (x, y): (i8, i8), by: Vec2, least: Vec2) -> Rect {
    let mut out = rect;
    match x {
        -1 => out.min.x = (out.min.x + by.x).min(out.max.x - least.x),
        1 => out.max.x = (out.max.x + by.x).max(out.min.x + least.x),
        _ => {}
    }
    match y {
        -1 => out.min.y = (out.min.y + by.y).min(out.max.y - least.y),
        1 => out.max.y = (out.max.y + by.y).max(out.min.y + least.y),
        _ => {}
    }
    out
}

impl PlacedWindow {
    /// Draws it at `place`, which moving and pulling change; `add` draws
    /// what is in it, given the whole of its room.
    pub(crate) fn show(
        self,
        ctx: &Context,
        place: &mut Option<Rect>,
        add: impl FnOnce(&mut Ui, Rect),
    ) -> WasPlaced {
        let screen = ctx.content_rect();
        let shown = fitted(*place, self.standard, self.least, screen);
        let style = ctx.global_style();
        let frame = Frame::window(&style)
            .inner_margin(Margin::ZERO)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0, theme::BORDER))
            .multiply_with_opacity(self.opacity);
        let mut now = shown;
        let mut let_go = false;
        let drawn = egui::Window::new(&self.title)
            .id(self.id)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .constrain(false)
            .frame(frame)
            .fixed_pos(shown.min)
            .show(ctx, |ui| {
                ui.set_opacity(self.opacity);
                ui.set_min_size(shown.size());
                ui.set_max_size(shown.size());
                ui.spacing_mut().item_spacing.y = 0.0;
                let rect = Rect::from_min_size(ui.max_rect().min, shown.size());
                // Under everything in the title bar, so its field and
                // buttons come first.
                let title = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE_HEIGHT));
                let title = ui.interact(title, self.id.with("title"), Sense::DRAG);
                if title.dragged() {
                    now = now.translate(title.drag_delta());
                }
                let_go |= title.drag_stopped();
                add(ui, rect);
                for side in [(-1, 0), (1, 0), (0, 1), (-1, 1), (1, 1)] {
                    let grip =
                        ui.interact(grip(rect, side), self.id.with(("edge", side)), Sense::DRAG);
                    if grip.hovered() || grip.dragged() {
                        ui.ctx().set_cursor_icon(match side {
                            (_, 0) => CursorIcon::ResizeHorizontal,
                            (0, _) => CursorIcon::ResizeVertical,
                            (1, _) => CursorIcon::ResizeNwSe,
                            _ => CursorIcon::ResizeNeSw,
                        });
                    }
                    if grip.dragged() {
                        now = pulled(now, side, grip.drag_delta(), self.least);
                    }
                    let_go |= grip.drag_stopped();
                }
            });
        if now != shown {
            *place = Some(now);
            ctx.request_repaint();
        }
        let layer = drawn.map_or(LayerId::background(), |d| d.response.layer_id);
        WasPlaced {
            rect: shown,
            layer,
            let_go,
        }
    }
}

/// Where the mouse takes hold of the `side` of a window at `rect`.
fn grip(rect: Rect, side: (i8, i8)) -> Rect {
    let corner = 3.0 * EDGE;
    let along = |s: i8, least: f32, most: f32, other: bool| match s {
        -1 => (least - 1.0, least + if other { corner } else { EDGE }),
        1 => (most - if other { corner } else { EDGE }, most + 1.0),
        _ => (least + corner, most - corner),
    };
    let both = side.0 != 0 && side.1 != 0;
    let (x0, x1) = along(side.0, rect.min.x, rect.max.x, both);
    let (y0, y1) = along(side.1, rect.min.y, rect.max.y, both);
    // (Not over the title bar, which moves it.)
    let y0 = y0.max(rect.min.y + TITLE_HEIGHT);
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1.max(y0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDARD: Vec2 = vec2(860.0, 620.0);
    const LEAST: Vec2 = vec2(620.0, 420.0);

    fn screen(width: f32, height: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(width, height))
    }

    #[test]
    fn it_starts_right_of_the_middle_and_comes_back_where_it_was() {
        let big = screen(1920.0, 1080.0);
        let first = fitted(None, STANDARD, LEAST, big);
        assert_eq!(first.size(), STANDARD);
        assert!(first.center().x > big.center().x && big.contains_rect(first));
        let left = Rect::from_min_size(pos2(40.0, 60.0), vec2(700.0, 500.0));
        assert_eq!(fitted(Some(left), STANDARD, LEAST, big), left);
    }

    #[test]
    fn it_is_whole_in_any_app_window_wherever_it_was_left() {
        let places = [
            None,
            Some(Rect::from_min_size(pos2(5000.0, -900.0), STANDARD)),
            Some(Rect::from_min_size(
                pos2(-300.0, 4000.0),
                vec2(9000.0, 9000.0),
            )),
            Some(Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.0))),
            Some(Rect::NAN),
            Some(Rect::NOTHING),
        ];
        for (width, height) in [
            (1920.0, 1080.0),
            (960.0, 600.0),
            (480.0, 300.0),
            (320.0, 200.0),
        ] {
            let app = screen(width, height);
            for place in places {
                let shown = fitted(place, STANDARD, LEAST, app);
                assert!(app.contains_rect(shown), "{place:?} in {app:?}: {shown:?}");
                let least = LEAST.min(app.size() - Vec2::splat(2.0 * AIR));
                assert!(shown.width() >= least.x && shown.height() >= least.y);
            }
        }
    }

    #[test]
    fn an_edge_pulled_leaves_the_others_and_stops_at_the_least() {
        let rect = Rect::from_min_size(pos2(100.0, 100.0), STANDARD);
        let wider = pulled(rect, (1, 0), vec2(50.0, 99.0), LEAST);
        assert_eq!((wider.min, wider.max.y), (rect.min, rect.max.y));
        assert_eq!(wider.width(), 910.0);
        let small = pulled(rect, (-1, 1), vec2(5000.0, -5000.0), LEAST);
        assert_eq!(small.size(), LEAST);
        assert_eq!((small.max.x, small.min.y), (rect.max.x, rect.min.y));
    }
}
