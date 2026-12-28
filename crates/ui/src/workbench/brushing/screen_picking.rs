//! Taking a colour from anywhere on any screen
//! ([decision 0359](../../../../../docs/decisions/0359-colours-from-any-screen.md)):
//! press an eyedropper button and keep holding, drag to any spot, let go.
//!
//! The mouse belongs to our window from the press until the button comes
//! up, so no other program is clicked. The app reads the colour under it
//! ([`Workbench::wants_screen_colour`], [`Workbench::set_screen_colour`])
//! while the button is held, and at no other time. It is shown and, once
//! let go, taken; it is kept nowhere else.

use super::super::Workbench;
use crate::text::tr;
use crate::theme;
use egui::{Color32, CornerRadius, Id, Key, Modifiers, Pos2, Rect, Stroke, pos2, vec2};

/// How far the mouse goes from the press before it is a drag, in points.
const A_DRAG: f32 = 8.0;
/// How big the patch is, and how far from the mouse, in points: never under
/// it, or its own colour would be read.
const PATCH: egui::Vec2 = vec2(96.0, 34.0);
const BESIDE: f32 = 22.0;
/// How often the colour is read while nothing else is drawn, in seconds.
const EVERY: f32 = 1.0 / 30.0;

/// The eyedropper buttons as last drawn, and in which pass.
type Buttons = (u64, Vec<Rect>);

fn buttons_id() -> Id {
    Id::new("eyedropper_buttons")
}

/// Tells that an eyedropper button was drawn at `rect`: a drag may begin on
/// it.
pub(crate) fn note_button(ctx: &egui::Context, rect: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let (at, buttons) = d.get_temp_mut_or_default::<Buttons>(buttons_id());
        if *at != pass {
            (*at, *buttons) = (pass, Vec::new());
        }
        buttons.push(rect);
    });
}

/// Taking a colour from the screens.
#[derive(Debug, Default)]
pub(in crate::workbench) struct ScreenPicking {
    /// Whether the app can read them.
    can: bool,
    /// Where the button was pressed, while it is held.
    from: Option<Pos2>,
    /// Whether the mouse left the button: a colour is being taken.
    taking: bool,
    /// The colour under the mouse as last read.
    colour: Option<[u8; 3]>,
}

impl Workbench {
    /// Tells whether the app can read the colour of any place on the
    /// screens, so that the eyedropper can be dragged there.
    pub fn set_reads_screens(&mut self, can: bool) {
        self.brushing.screen.can = can;
    }

    /// Whether the colour under the mouse, wherever it is, is to be read
    /// now: only while an eyedropper is dragged.
    pub fn wants_screen_colour(&self) -> bool {
        self.brushing.screen.taking
    }

    /// The colour under the mouse, read by the app; `None` when there is
    /// none to read.
    pub fn set_screen_colour(&mut self, colour: Option<[u8; 3]>) {
        self.brushing.screen.colour = colour;
    }

    /// Follows an eyedropper's drag, before anything else reads the mouse
    /// and the keys.
    pub(in crate::workbench) fn pick_from_screens(&mut self, ctx: &egui::Context) {
        let screen = &mut self.brushing.screen;
        if !screen.can {
            return;
        }
        let (pressed, held, at, focused) = ctx.input(|i| {
            let pressed = i.pointer.primary_pressed();
            let from = i.pointer.press_origin().filter(|_| pressed);
            (
                from,
                i.pointer.primary_down(),
                i.pointer.latest_pos(),
                i.focused,
            )
        });
        if let Some(at) = pressed {
            let buttons = ctx.data(|d| d.get_temp::<Buttons>(buttons_id()));
            // (Those of the last pass or the one before: still there.)
            let there = buttons.is_some_and(|(pass, buttons)| {
                pass + 2 >= ctx.cumulative_pass_nr() && buttons.iter().any(|b| b.contains(at))
            });
            screen.from = there.then_some(at);
            (screen.taking, screen.colour) = (false, None);
        }
        let Some(from) = screen.from else { return };
        let away = at.is_none_or(|at| at.distance(from) > A_DRAG);
        if held && away && !screen.taking {
            screen.taking = true;
            self.note = Some(
                tr("Let go over any spot, in any program, to take its colour. Esc: no colour.")
                    .to_string(),
            );
        }
        let escaped =
            screen.taking && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escaped || !focused {
            let was = std::mem::take(&mut screen.taking);
            screen.from = None;
            if was {
                self.note = None;
            }
            return;
        }
        if held {
            if screen.taking {
                show_patch(ctx, at, screen.colour);
                ctx.request_repaint_after(std::time::Duration::from_secs_f32(EVERY));
            }
            return;
        }
        // Let go.
        screen.from = None;
        if !std::mem::take(&mut screen.taking) {
            return;
        }
        let colour = screen.colour.take();
        // (The button itself was not clicked: nothing waits for a click.)
        self.attributes.picking = false;
        match colour {
            Some(colour) => self.take_up_colour(colour, tr("the screen")),
            None => self.note = Some(tr("The colour there couldn't be read.").to_string()),
        }
    }
}

/// Where the patch goes for a mouse at `at` in a window of `window`: beside
/// it, inside the window, at its nearest edge when the mouse is outside.
fn patch_at(window: Rect, at: Option<Pos2>) -> Rect {
    let at = at.unwrap_or(window.left_top());
    let room = window.shrink(4.0);
    let x = match at.x + BESIDE + PATCH.x <= room.right() {
        true => at.x + BESIDE,
        false => at.x - BESIDE - PATCH.x,
    };
    let y = match at.y + BESIDE + PATCH.y <= room.bottom() {
        true => at.y + BESIDE,
        false => at.y - BESIDE - PATCH.y,
    };
    let clamp = |v: f32, least: f32, most: f32| v.clamp(least, most.max(least));
    Rect::from_min_size(
        pos2(
            clamp(x, room.left(), room.right() - PATCH.x),
            clamp(y, room.top(), room.bottom() - PATCH.y),
        ),
        PATCH,
    )
}

/// Shows `colour` beside the mouse at `at`, over everything.
fn show_patch(ctx: &egui::Context, at: Option<Pos2>, colour: Option<[u8; 3]>) {
    let rect = patch_at(ctx.content_rect(), at);
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::new("screen_colour"));
    let painter = ctx.layer_painter(layer);
    painter.rect(
        rect,
        CornerRadius::same(4),
        theme::PALETTE,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Outside,
    );
    let [r, g, b] = colour.unwrap_or_default();
    let square = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(26.0, 26.0));
    painter.rect_filled(square, 2.0, Color32::from_rgb(r, g, b));
    let words = colour.map_or("?".to_string(), paint::palette::hex);
    painter.text(
        pos2(square.right() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        words,
        egui::FontId::monospace(11.0),
        theme::TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_patch_is_in_the_window_and_never_under_the_mouse() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let far = [
            Some(pos2(400.0, 300.0)),
            Some(pos2(799.0, 599.0)),
            Some(pos2(1.0, 599.0)),
            // On a screen to the left, above, and far to the right.
            Some(pos2(-1900.0, 40.0)),
            Some(pos2(300.0, -1000.0)),
            Some(pos2(5000.0, 5000.0)),
            None,
        ];
        for at in far {
            let patch = patch_at(window, at);
            assert!(window.contains_rect(patch), "{at:?}: {patch:?}");
            if let Some(at) = at {
                assert!(!patch.expand(4.0).contains(at), "{at:?}: {patch:?}");
            }
        }
        // A window smaller than the patch: no panic.
        patch_at(Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0)), None);
    }
}
