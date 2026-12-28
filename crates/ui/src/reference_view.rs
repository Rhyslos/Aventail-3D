//! The reference picture on the Paint page
//! ([decision 0355](../../../docs/decisions/0355-a-reference-picture.md)):
//! the project's picture to paint by, in a corner of the view. A click takes
//! the colour there, a drag takes it to another corner, its inner corner
//! sizes it, and × puts it away.

use crate::text::tr;
use crate::theme;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use paint::Reference;
use serde::{Deserialize, Serialize};

/// Accessible names of the picture, its size handle and its ×.
pub(crate) const REFERENCE_LABEL: &str = crate::text!("Reference picture");
pub(crate) const SIZE_LABEL: &str = crate::text!("Size of the reference picture");
pub(crate) const AWAY_LABEL: &str = crate::text!("Put the reference picture away");

/// How far it lies from the view's edges.
const MARGIN: f32 = 10.0;
/// The least it is wide and high, in points.
const LEAST: f32 = 60.0;
/// The most of the view it takes, each way.
const MOST_OF_THE_VIEW: f32 = 0.75;
/// How far it is dragged before that is a move, in points.
const A_MOVE: f32 = 4.0;
/// How big the size handle and the × are to grab.
const GRAB: f32 = 20.0;

/// Where the reference picture lies in the view, kept between sessions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReferencePlace {
    /// Whether it is put away.
    pub hidden: bool,
    /// Whether it lies on the right, and at the bottom.
    pub right: bool,
    /// See `right`.
    pub bottom: bool,
    /// How wide it is, in points.
    pub width: f32,
}

impl Default for ReferencePlace {
    fn default() -> Self {
        Self {
            hidden: false,
            right: true,
            bottom: false,
            width: 170.0,
        }
    }
}

/// The picture as the graphics card has it: which one, how big, and the
/// texture.
#[derive(Clone)]
struct Shown {
    key: u64,
    size: (u32, u32),
    texture: egui::TextureHandle,
}

/// Where a picture `size` pixels big lies in `room`.
fn rect_in(room: Rect, place: &ReferencePlace, size: (u32, u32)) -> Rect {
    let tall = size.1.max(1) as f32 / size.0.max(1) as f32;
    let most = room.size() * MOST_OF_THE_VIEW;
    // (Neither side under the least, unless the view is that small.)
    let widest = most.x.min(most.y / tall).max(1.0);
    let least = LEAST.max(LEAST / tall).min(widest);
    let width = if place.width.is_finite() {
        place.width.clamp(least, widest)
    } else {
        widest
    };
    let size = vec2(width, width * tall);
    let x = match place.right {
        true => room.right() - size.x,
        false => room.left(),
    };
    let y = match place.bottom {
        true => room.bottom() - size.y,
        false => room.top(),
    };
    Rect::from_min_size(pos2(x, y), size)
}

/// The corner of `room` nearest to `at`: whether it is on the right, and at
/// the bottom.
fn corner_at(room: Rect, at: Pos2) -> (bool, bool) {
    (at.x > room.center().x, at.y > room.center().y)
}

/// The texture of `reference`, near `across` pixels wide on screen: of a
/// smaller copy when it is shown small, so that fine detail doesn't glitter.
fn texture(ctx: &egui::Context, reference: &Reference, across: f32) -> egui::TextureId {
    let id = egui::Id::new("reference_picture_shown");
    let (width, height) = reference.picture.size();
    let share = width.max(height) as f32 / width.max(1) as f32;
    let most = (across * share * 2.0).clamp(1.0, 65_536.0) as u32;
    let picture = reference.picture.fitted(most.max(2));
    let shown = ctx.data(|d| d.get_temp::<Shown>(id));
    if let Some(shown) =
        shown.filter(|s| s.key == reference.picture.key() && s.size == picture.size())
    {
        return shown.texture.id();
    }
    let (w, h) = picture.size();
    let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], picture.rgba());
    let texture = ctx.load_texture("reference picture", image, egui::TextureOptions::LINEAR);
    let shown = Shown {
        key: reference.picture.key(),
        size: picture.size(),
        texture,
    };
    let texture = shown.texture.id();
    ctx.data_mut(|d| d.insert_temp(id, shown));
    texture
}

/// Lets go of the texture, when no picture shows.
pub(crate) fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Shown>(egui::Id::new("reference_picture_shown")));
}

/// Draws `reference` over the view, which leaves `room` free, and moves and
/// sizes it. The colour clicked on, if one was; `pick`: take the one under
/// the mouse (P).
pub(crate) fn show(
    ctx: &egui::Context,
    room: Rect,
    reference: &Reference,
    place: &mut ReferencePlace,
    pick: bool,
) -> Option<[u8; 3]> {
    let room = room.shrink(MARGIN);
    if place.hidden || room.width() < LEAST || room.height() < LEAST {
        return None;
    }
    let mut rect = rect_in(room, place, reference.picture.size());
    let id = egui::Id::new("reference_picture");
    let mut taken = None;
    // While it is dragged it goes with the mouse.
    let held = ctx.data(|d| d.get_temp::<Vec2>(id));
    if let Some(by) = held {
        rect = rect.translate(by);
    }
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            let picture = ui.allocate_rect(rect, Sense::click_and_drag());
            picture
                .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(REFERENCE_LABEL)));
            let across = rect.width() * ui.ctx().pixels_per_point();
            let texture = texture(ui.ctx(), reference, across);
            let painter = ui.painter();
            painter.rect_filled(rect, 3.0, theme::UV_BACKGROUND);
            let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            painter.image(texture, rect, whole, Color32::WHITE);
            painter.rect_stroke(
                rect,
                3.0,
                Stroke::new(1.0, theme::BORDER),
                egui::StrokeKind::Outside,
            );
            let at = |p: Pos2| {
                let p = (p - rect.min) / rect.size();
                glam::Vec2::new(p.x, p.y)
            };
            if picture.clicked()
                && let Some(p) = picture.interact_pointer_pos()
            {
                taken = reference.colour_at(at(p));
            }
            if pick && let Some(p) = ui.ctx().pointer_latest_pos().filter(|p| rect.contains(*p)) {
                taken = reference.colour_at(at(p));
            }
            // Moved: with the mouse, and to the nearest corner once let go.
            if picture.dragged() {
                let by = held.unwrap_or_default() + picture.drag_delta();
                ui.ctx().data_mut(|d| d.insert_temp(id, by));
            } else if let Some(by) = held {
                ui.ctx().data_mut(|d| d.remove::<Vec2>(id));
                (place.right, place.bottom) = corner_at(room, rect.center());
                // (A slow press, hardly moved, was meant as a click.)
                if by.length() < A_MOVE
                    && let Some(p) = picture.interact_pointer_pos()
                {
                    taken = reference.colour_at(at(p));
                }
            }
            // The corner towards the middle of the view sizes it.
            let inner = pos2(
                if place.right {
                    rect.left()
                } else {
                    rect.right()
                },
                if place.bottom {
                    rect.top()
                } else {
                    rect.bottom()
                },
            );
            let inwards = vec2(
                if place.right { 1.0 } else { -1.0 },
                if place.bottom { 1.0 } else { -1.0 },
            );
            let grip = Rect::from_two_pos(inner, inner + inwards * GRAB);
            let size = ui.interact(grip, id.with("size"), Sense::drag());
            size.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, tr(SIZE_LABEL)));
            if size.dragged() {
                // From the width it shows, so that it follows the mouse at
                // once however wide it was asked to be.
                place.width = rect.width() - size.drag_delta().x * inwards.x;
                let shown = rect_in(room, place, reference.picture.size());
                place.width = shown.width();
            }
            let over = ui.rect_contains_pointer(rect) || size.dragged();
            let away = Rect::from_two_pos(
                pos2(rect.right(), rect.top()),
                pos2(rect.right() - GRAB, rect.top() + GRAB),
            );
            // (Where the size handle lies at the top right, × is left of it.)
            let away = match place.bottom && !place.right {
                true => away.translate(vec2(-GRAB, 0.0)),
                false => away,
            };
            let close = ui.interact(away, id.with("away"), Sense::click());
            close.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(AWAY_LABEL)));
            if over {
                let painter = ui.painter();
                let lit = |on: bool| if on { Color32::WHITE } else { theme::TEXT };
                painter.rect_filled(away.shrink(2.0), 3.0, theme::PALETTE);
                let cross = away.shrink(6.5);
                let ink = Stroke::new(1.5, lit(close.hovered()));
                painter.line_segment([cross.left_top(), cross.right_bottom()], ink);
                painter.line_segment([cross.right_top(), cross.left_bottom()], ink);
                let corner = inner + inwards * 4.0;
                painter.rect_filled(grip.shrink(2.0), 3.0, theme::PALETTE);
                let ink = Stroke::new(1.5, lit(size.hovered() || size.dragged()));
                let arm = GRAB - 9.0;
                painter.line_segment([corner, corner + vec2(arm * inwards.x, 0.0)], ink);
                painter.line_segment([corner, corner + vec2(0.0, arm * inwards.y)], ink);
            }
            if size.hovered() || size.dragged() {
                let along = inwards.x * inwards.y > 0.0;
                ui.ctx().set_cursor_icon(match along {
                    true => egui::CursorIcon::ResizeNwSe,
                    false => egui::CursorIcon::ResizeNeSw,
                });
            } else if picture.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if picture.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            let away = close
                .on_hover_text(tr("Put it away. Show has it again"))
                .clicked();
            size.on_hover_text(tr("Drag to size it"));
            picture.on_hover_text(tr("Click to take a colour. Drag to another corner"));
            if away {
                place.hidden = true;
            }
        });
    taken
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = Rect {
        min: pos2(10.0, 50.0),
        max: pos2(610.0, 450.0),
    };

    #[test]
    fn it_lies_in_its_corner_and_never_takes_the_whole_view() {
        for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
            for size in [(400, 300), (2048, 32), (16, 2048)] {
                for width in [0.0, 200.0, 9000.0, f32::NAN] {
                    let place = ReferencePlace {
                        right,
                        bottom,
                        width,
                        hidden: false,
                    };
                    let rect = rect_in(ROOM, &place, size);
                    assert!(ROOM.expand(0.1).contains_rect(rect), "{rect:?} {size:?}");
                    assert!(rect.width() <= ROOM.width() * MOST_OF_THE_VIEW + 0.1);
                    assert!(rect.height() <= ROOM.height() * MOST_OF_THE_VIEW + 0.1);
                    assert_eq!(corner_at(ROOM, rect.center()), (right, bottom), "{size:?}");
                    let tall = size.1 as f32 / size.0 as f32;
                    assert!((rect.height() / rect.width() / tall - 1.0).abs() < 0.01);
                }
            }
        }
    }
}
