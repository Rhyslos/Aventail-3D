//! The quad menu ([decision 0094](../../../docs/decisions/0094-quad-menu.md)):
//! four short lists of commands around the mouse, opened by a right-click
//! in the viewport when switched on in Settings (off as standard). The
//! layout is 3ds Max's, the contents our own: what to show and hide on the
//! left, the modes and the current mode's tools on the right.
//!
//! This module only draws the menu and says what was picked; the
//! workbench fills it and carries the pick out.

use crate::commands::CommandId;
use crate::focus::WhyNot;
use crate::palette::Mode;
use crate::theme;
use egui::{Id, Pos2, Rect, RichText, Ui, Vec2, pos2, vec2};

/// Something the quad menu can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuadAction {
    /// A command from the command list.
    Command(CommandId),
    /// Switch to a mode.
    Mode(Mode),
    /// Undo or redo.
    Undo,
    Redo,
    /// Hide the selection, or everything else.
    HideSelection,
    HideOthers,
    /// Show everything hidden.
    ShowAll,
    /// Add an edit layer to the selection (decision 0091).
    AddEditLayer,
    /// Snap to, or Align (decision 0093).
    SnapTo,
    Align,
}

/// One entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct QuadItem {
    pub(crate) label: String,
    /// Its key, shown on the right.
    pub(crate) shortcut: Option<String>,
    /// Why it can't be used now, if it can't.
    pub(crate) unavailable: Option<String>,
    /// Whether it is the current mode.
    pub(crate) current: bool,
    pub(crate) action: QuadAction,
}

impl QuadItem {
    /// An entry that can be used now.
    pub(crate) fn new(label: impl Into<String>, action: QuadAction) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            unavailable: None,
            current: false,
            action,
        }
    }
}

/// One of the four lists, with its heading.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Quadrant {
    pub(crate) title: &'static str,
    pub(crate) items: Vec<QuadItem>,
}

const GAP: f32 = 5.0;
const WIDTH: f32 = 180.0;
/// A row's height, to guess a list's size before it was ever drawn.
const ROW: f32 = 24.0;

/// `value` kept between `low` and `high`, or halfway when they cross.
fn between(value: f32, low: f32, high: f32) -> f32 {
    if low > high {
        (low + high) / 2.0
    } else {
        value.clamp(low, high)
    }
}

/// Where each list's top left corner goes, for lists of `sizes` (top left,
/// top right, bottom left, bottom right) opened at `at`: around the mouse,
/// moved together so that all fit on `screen`. Two lists too tall to stand
/// one above the other go side by side, the bottom one further out, so none
/// covers another.
fn places(at: Pos2, sizes: [Vec2; 4], screen: Rect) -> [Pos2; 4] {
    let screen = screen.shrink(GAP);
    let beside = |top: usize, bottom: usize| {
        let (a, b) = (sizes[top], sizes[bottom]);
        a.y > 0.0 && b.y > 0.0 && a.y + b.y + 2.0 * GAP > screen.height()
    };
    let (left_beside, right_beside) = (beside(0, 2), beside(1, 3));
    let width = |top: usize, bottom: usize, beside: bool| {
        if beside {
            sizes[top].x + 2.0 * GAP + sizes[bottom].x
        } else {
            sizes[top].x.max(sizes[bottom].x)
        }
    };
    let x = between(
        at.x,
        screen.left() + width(0, 2, left_beside) + GAP,
        screen.right() - width(1, 3, right_beside) - GAP,
    );
    let column = |top: usize, bottom: usize, beside: bool| {
        let (a, b) = (sizes[top].y, sizes[bottom].y);
        if beside {
            let top_at = between(at.y - GAP - a, screen.top(), screen.bottom() - a);
            let bottom_at = between(at.y + GAP, screen.top(), screen.bottom() - b);
            (top_at, bottom_at)
        } else {
            let y = between(at.y, screen.top() + a + GAP, screen.bottom() - b - GAP);
            (y - GAP - a, y + GAP)
        }
    };
    let (y0, y2) = column(0, 2, left_beside);
    let (y1, y3) = column(1, 3, right_beside);
    let out = |beside: bool, top: usize| {
        if beside {
            sizes[top].x + 2.0 * GAP
        } else {
            0.0
        }
    };
    [
        pos2(x - GAP - sizes[0].x, y0),
        pos2(x + GAP, y1),
        pos2(x - GAP - sizes[2].x - out(left_beside, 0), y2),
        pos2(x + GAP + out(right_beside, 1), y3),
    ]
}

/// The quad menu: where it is open, if it is.
#[derive(Debug, Clone, Default)]
pub(crate) struct QuadMenu {
    at: Option<Pos2>,
    /// Whether a key opened it: its lists then stand under one another, and
    /// the arrows go through all of them.
    by_key: bool,
    /// Where its lists were drawn last frame, to tell a click outside.
    rects: Vec<Rect>,
}

impl QuadMenu {
    /// Opens it around `at`; as one list there, if it was asked for by a key.
    pub(crate) fn open(&mut self, at: Pos2, by_key: bool) {
        self.at = Some(at);
        self.by_key = by_key;
        self.rects.clear();
    }

    pub(crate) fn close(&mut self) {
        self.at = None;
        self.rects.clear();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.at.is_some()
    }

    /// Draws it, if open, with `quadrants` (top left, top right, bottom
    /// left, bottom right). Returns what was picked. Esc or a click
    /// outside it closes it.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        quadrants: &[Quadrant; 4],
    ) -> Option<QuadAction> {
        let at = self.at?;
        let pressed_outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer.interact_pos().is_some_and(|p| {
                    !self.rects.is_empty() && !self.rects.iter().any(|r| r.contains(p))
                })
        });
        if pressed_outside
            || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.close();
            return None;
        }
        if self.by_key {
            return self.show_as_one(ctx, at, quadrants);
        }
        let mut picked = None;
        let mut rects = Vec::new();
        // Each list's size, as last drawn with as many entries.
        let id = |index: usize| Id::new(("quad menu", index, quadrants[index].items.len()));
        let sizes = std::array::from_fn(|index| {
            let rows = quadrants[index].items.len();
            if rows == 0 {
                return Vec2::ZERO;
            }
            ctx.memory(|m| m.area_rect(id(index)))
                .map(|r| r.size())
                .filter(|s| s.y > ROW)
                .unwrap_or(vec2(WIDTH + 14.0, (rows + 1) as f32 * ROW))
        });
        let corners = places(at, sizes, ctx.content_rect());
        for (index, quadrant) in quadrants.iter().enumerate() {
            if quadrant.items.is_empty() {
                continue;
            }
            let area = egui::Area::new(id(index))
                .order(egui::Order::Foreground)
                .fixed_pos(corners[index])
                .constrain(true)
                .show(ctx, |ui| {
                    egui::Frame::menu(ui.style())
                        .show(ui, |ui| {
                            ui.set_width(WIDTH);
                            // Full-width rows, so keys line up on the right.
                            ui.with_layout(
                                egui::Layout::top_down_justified(egui::Align::LEFT),
                                |ui| list(ui, quadrant),
                            )
                            .inner
                        })
                        .inner
                });
            rects.push(area.response.rect);
            if area.inner.is_some() {
                picked = area.inner;
            }
        }
        // A dot where it was opened.
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::new("quad dot"),
        ))
        .circle_filled(at, 3.0, theme::accent(ctx).colors().light);
        self.rects = rects;
        if picked.is_some() {
            self.close();
        }
        picked
    }

    /// Its four lists as one, for the keyboard.
    fn show_as_one(
        &mut self,
        ctx: &egui::Context,
        at: Pos2,
        quadrants: &[Quadrant; 4],
    ) -> Option<QuadAction> {
        let area = egui::Area::new(Id::new("quad menu, one list"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain(true)
            .show(ctx, |ui| {
                crate::focus::keep(ui, crate::focus::Kind::PopUp);
                egui::Frame::menu(ui.style())
                    .show(ui, |ui| {
                        ui.set_width(WIDTH);
                        crate::dialog::scrolls_when_low(ui, |ui| {
                            let lay = egui::Layout::top_down_justified(egui::Align::LEFT);
                            ui.with_layout(lay, |ui| {
                                let full = quadrants.iter().filter(|q| !q.items.is_empty());
                                full.filter_map(|quadrant| list(ui, quadrant)).last()
                            })
                            .inner
                        })
                    })
                    .inner
            });
        self.rects = vec![area.response.rect];
        if area.inner.is_some() {
            self.close();
        }
        area.inner
    }
}

/// One list: its heading, then its entries. Returns the one clicked.
fn list(ui: &mut Ui, quadrant: &Quadrant) -> Option<QuadAction> {
    crate::dialog::menu_style(ui.style_mut());
    ui.label(
        RichText::new(quadrant.title)
            .small()
            .color(theme::TEXT_WEAK),
    );
    let mut picked = None;
    for item in &quadrant.items {
        let mut button = egui::Button::selectable(item.current, &item.label);
        if let Some(keys) = &item.shortcut {
            button = button.shortcut_text(keys.as_str());
        }
        let response = ui.add_enabled(item.unavailable.is_none(), button);
        let response = match &item.unavailable {
            Some(why) => response.greyed_because(why),
            None => response,
        };
        if response.clicked() {
            picked = Some(item.action);
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects(at: Pos2, sizes: [Vec2; 4], screen: Rect) -> Vec<Rect> {
        places(at, sizes, screen)
            .into_iter()
            .zip(sizes)
            .filter(|(_, s)| s.y > 0.0)
            .map(|(p, s)| Rect::from_min_size(p, s))
            .collect()
    }

    #[test]
    fn in_the_middle_the_lists_stand_around_the_mouse() {
        let sizes = [
            vec2(194.0, 150.0),
            vec2(194.0, 200.0),
            vec2(194.0, 120.0),
            vec2(194.0, 300.0),
        ];
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
        let at = pos2(900.0, 500.0);
        let [a, b, c, d] = places(at, sizes, screen);
        assert_eq!(a, pos2(900.0 - GAP - 194.0, 500.0 - GAP - 150.0));
        assert_eq!(b, pos2(900.0 + GAP, 500.0 - GAP - 200.0));
        assert_eq!(c, pos2(900.0 - GAP - 194.0, 500.0 + GAP));
        assert_eq!(d, pos2(900.0 + GAP, 500.0 + GAP));
    }

    #[test]
    fn no_list_covers_another_or_leaves_the_window() {
        // The December 2026 review: right-clicking low in a 1280 × 720
        // window, Tools covered Modes.
        let screens = [
            vec2(1280.0, 720.0),
            vec2(1440.0, 900.0),
            vec2(1024.0, 576.0),
        ];
        for screen in screens.map(|s| Rect::from_min_size(Pos2::ZERO, s)) {
            for tools in [0.0, 100.0, 420.0, 560.0] {
                let sizes = [
                    vec2(194.0, 170.0),
                    vec2(194.0, 220.0),
                    vec2(194.0, 90.0),
                    vec2(if tools > 0.0 { 194.0 } else { 0.0 }, tools),
                ];
                for x in [0.0, 300.0, 700.0, screen.right()] {
                    for y in [0.0, 200.0, 500.0, screen.bottom()] {
                        let all = rects(pos2(x, y), sizes, screen);
                        for (i, a) in all.iter().enumerate() {
                            assert!(screen.contains_rect(*a), "{a:?} leaves {screen:?}");
                            for b in &all[i + 1..] {
                                let both = a.intersect(*b);
                                assert!(!both.is_positive(), "{a:?} covers {b:?} from {x} {y}");
                            }
                        }
                    }
                }
            }
        }
    }
}
