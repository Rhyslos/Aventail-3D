//! The parts every window is built from, so they all look and behave the
//! same ([decision 0087](../../../docs/decisions/0087-one-look-for-every-window.md)):
//! a title bar with the window's name, anything it chooses at the top
//! (Export's Made for) and a close button; a body, or a side list of
//! sections beside one; and a footer with a short note on the left and
//! the buttons on the right, the main one in the accent colour.
//!
//! Inside, settings are rows with their name on the left and the control on
//! the right, under small section headings. Two to four choices are a
//! [`segmented`] row; five or more, or choices with a word of explanation
//! each, a [`drop_down`].
//!
//! A window is drawn with [`Dialog::show`], whose closure gets a
//! [`DialogUi`] and calls its parts in order: [`DialogUi::header`], then
//! [`DialogUi::body`] or [`DialogUi::sections`], then
//! [`DialogUi::footer`].
//!
//! Each can be used with the keyboard alone, tells screen readers what it is,
//! and gives the keyboard back when it closes, without a word in the window
//! itself ([`crate::focus`], [decision 0367](../../../docs/decisions/0367-windows-by-keys.md)).
//! A question goes to its main button first; one whose main button changes
//! something that is better thought over has a [`safe_button`].

use crate::focus::{self, Kind, WithKeys};
use crate::text::tr;
use crate::theme;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

/// The window's title.
pub(crate) fn title_font(ctx: &egui::Context) -> FontId {
    theme::semibold(ctx, 15.0)
}

/// A section heading inside a window.
pub(crate) fn heading_font(ctx: &egui::Context) -> FontId {
    theme::semibold(ctx, 12.5)
}

/// Help and summaries.
pub(crate) fn help_font() -> FontId {
    FontId::proportional(11.5)
}

/// How wide the names of settings are, so the controls line up.
pub(crate) const NAME_WIDTH: f32 = 128.0;

/// How wide a side list of sections is.
pub(crate) const SIDE_WIDTH: f32 = 190.0;

/// What a window has above and below its body: the title bar, the footer
/// and the margins, with a little air.
const AROUND_THE_BODY: f32 = 160.0;

/// The space around a window's contents.
const PADDING: i8 = 18;

/// The text colour of something switched on: a quiet green.
pub(crate) const ON: Color32 = Color32::from_rgb(0x6f, 0xcf, 0x97);

/// A window built from the shared parts.
pub(crate) struct Dialog {
    id: Id,
    title: String,
    width: f32,
    body_height: Option<f32>,
    kind: Kind,
    /// Where it sits in the app's window: the middle unless chosen.
    anchor: (Align2, [f32; 2]),
    /// The middle of a window that can be moved and made wider, as it
    /// opens.
    loose: Option<egui::Pos2>,
}

/// What happened to a window this frame.
pub(crate) struct DialogOutcome {
    /// Whether its close button was pressed.
    pub(crate) closed: bool,
}

impl Dialog {
    /// A window called `title`, `width` points wide, in the middle of the
    /// app's window.
    pub(crate) fn new(title: impl Into<String>, width: f32) -> Self {
        let title = title.into();
        Self {
            id: Id::new(("dialog", title.clone())),
            title,
            width,
            body_height: None,
            kind: Kind::Window,
            anchor: (Align2::CENTER_CENTER, [0.0, 0.0]),
            loose: None,
        }
    }

    /// Its id, when its title changes (About names the app).
    pub(crate) fn id(mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id = Id::new(("dialog", id));
        self
    }

    /// Gives the body (and the side list) this height: a window with
    /// sections keeps its size while switching between them. Taller
    /// contents scroll.
    pub(crate) fn body_height(mut self, height: f32) -> Self {
        self.body_height = Some(height);
        self
    }

    /// Places it at `align` of the app's window, `offset` points from
    /// there, instead of the middle: a window whose changes show live in
    /// the viewport sits out of the way (Align, decision 0093).
    pub(crate) fn anchor(mut self, align: Align2, offset: [f32; 2]) -> Self {
        self.anchor = (align, offset);
        self
    }

    /// A question: the rest of the app is dimmed and can't be used until
    /// it is answered.
    pub(crate) fn modal(mut self) -> Self {
        self.kind = Kind::Question;
        self
    }

    /// A window one works beside: with the mouse, the app's single keys go
    /// on working while it is open.
    pub(crate) fn beside(mut self) -> Self {
        self.kind = Kind::Beside;
        self
    }

    /// Lets it be moved, and made wider: it opens round `middle` (the middle
    /// of the app's window without one) and comes back where it was left.
    pub(crate) fn loose(mut self, middle: egui::Pos2) -> Self {
        self.loose = Some(middle);
        self
    }

    /// Draws the window; `add` draws its parts.
    pub(crate) fn show(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut DialogUi<'_>),
    ) -> DialogOutcome {
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(Margin::ZERO)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0, theme::BORDER));
        let mut closed = false;
        // Never wider or taller than the app's window: what is too long
        // scrolls, so the buttons at the foot can always be reached.
        let screen = ctx.content_rect().size();
        let width = self.width.min((screen.x - 24.0).max(200.0));
        let most = (screen.y - AROUND_THE_BODY).max(80.0);
        let title = self.title.clone();
        let body_height = self.body_height.map(|h| h.min(most));
        let (kind, loose) = (self.kind, self.loose.is_some());
        let contents = |ui: &mut Ui| {
            focus::keep(ui, kind);
            ui.set_width(if loose { ui.available_width() } else { width });
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut parts = DialogUi {
                ui,
                title: &title,
                body_height,
                most,
                closed: false,
            };
            add(&mut parts);
            closed = parts.closed;
            if kind == Kind::Question {
                focus::tell_question(ui, &title);
            }
        };
        if self.kind == Kind::Question {
            egui::Modal::new(self.id).frame(frame).show(ctx, contents);
            return DialogOutcome { closed };
        }
        let window = egui::Window::new(&self.title)
            .id(self.id)
            .title_bar(false)
            .collapsible(false)
            .frame(frame);
        let window = match self.loose {
            Some(middle) => window
                .pivot(Align2::CENTER_CENTER)
                .default_pos(middle)
                .default_width(width)
                .min_width(width.min(300.0))
                // (Left wider in a larger window, it comes back in.)
                .max_width((screen.x - 24.0).max(200.0))
                .resizable([true, false]),
            None => window.resizable(false).anchor(self.anchor.0, self.anchor.1),
        };
        window.show(ctx, contents);
        DialogOutcome { closed }
    }
}

/// The parts of one window, drawn in order.
pub(crate) struct DialogUi<'u> {
    ui: &'u mut Ui,
    title: &'u str,
    body_height: Option<f32>,
    /// The tallest a body may be in this app window.
    most: f32,
    closed: bool,
}

/// One entry of a side list.
pub(crate) struct Section<'a, S> {
    /// The section.
    pub(crate) id: S,
    /// Its name.
    pub(crate) name: &'a str,
    /// A word on its right: a count, "on" or "off".
    pub(crate) badge: Option<Badge>,
    /// Whether a line goes above it, to set it apart from those above.
    pub(crate) apart: bool,
    /// What screen readers (and tests) call it, if not its name.
    pub(crate) label: Option<String>,
}

/// A word on the right of a side list entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Badge {
    /// "on", in green.
    On,
    /// "off".
    Off,
}

impl<'u> DialogUi<'u> {
    /// Where it is, as far as it is drawn.
    pub(crate) fn rect(&self) -> Rect {
        self.ui.min_rect()
    }

    /// The title bar: the window's name, `extra` beside it, and a close
    /// button on the right (without `closable`, none: a question has to
    /// be answered).
    pub(crate) fn header(&mut self, closable: bool, extra: impl FnOnce(&mut Ui)) {
        let title = self.title;
        let mut close = false;
        Frame::new()
            .fill(theme::HEADER)
            .inner_margin(Margin::symmetric(PADDING, 12))
            .corner_radius(CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            })
            .show(self.ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.horizontal(|ui| {
                    ui.set_min_height(28.0);
                    let name = ui.label(
                        RichText::new(title)
                            .font(title_font(ui.ctx()))
                            .color(theme::TEXT_STRONG),
                    );
                    focus::title(ui, &name, title);
                    ui.add_space(10.0);
                    extra(ui);
                    if closable {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            close = close_button(ui).clicked();
                        });
                    }
                });
            });
        line(self.ui);
        if close {
            self.closed = true;
        }
    }

    /// The body, without a side list.
    pub(crate) fn body<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let (height, most) = (self.body_height, self.most);
        Frame::new()
            .inner_margin(Margin::symmetric(PADDING, 14))
            .show(self.ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                match height {
                    Some(height) => {
                        egui::ScrollArea::vertical()
                            .max_height(height)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_min_height(height);
                                let added = add(ui);
                                focus::show_focused(ui);
                                added
                            })
                            .inner
                    }
                    None => {
                        ui.set_max_height(most);
                        egui::ScrollArea::vertical()
                            .max_height(most)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                let added = add(ui);
                                focus::show_focused(ui);
                                added
                            })
                            .inner
                    }
                }
            })
            .inner
    }

    /// A side list of `sections` with `chosen` marked (a click chooses
    /// another), `note` at its foot, and the chosen section's settings
    /// beside it, drawn by `add`.
    pub(crate) fn sections<S: PartialEq + Copy, R>(
        &mut self,
        chosen: &mut S,
        sections: &[Section<'_, S>],
        note: Option<&str>,
        add: impl FnOnce(&mut Ui, S) -> R,
    ) -> R {
        let height = self.body_height.unwrap_or(360.0).min(self.most);
        let ui = &mut *self.ui;
        let top = ui.cursor().min;
        let full = ui.available_width();
        // The side list.
        let side = Rect::from_min_size(top, vec2(SIDE_WIDTH, height + 28.0));
        let mut side_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(side.shrink2(vec2(8.0, 10.0)))
                .layout(Layout::top_down_justified(Align::Min)),
        );
        side_ui.spacing_mut().item_spacing.y = 2.0;
        focus::tell_rows(&side_ui, tr("Sections"), false, false);
        for (at, section) in sections.iter().enumerate() {
            if section.apart {
                side_ui.add_space(6.0);
                let y = side_ui.cursor().min.y;
                side_ui.painter().hline(
                    side_ui.max_rect().x_range(),
                    y,
                    Stroke::new(1.0, theme::BORDER),
                );
                side_ui.add_space(8.0);
            }
            let lit = *chosen == section.id;
            let entry = side_entry(&mut side_ui, section, lit);
            let place = focus::Place {
                at,
                count: sections.len(),
                depth: None,
            };
            focus::tell_entry(&entry, place, lit);
            if entry.clicked() {
                *chosen = section.id;
            }
        }
        if let Some(note) = note {
            side_ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(note)
                            .font(help_font())
                            .color(theme::TEXT_WEAK),
                    )
                    .wrap(),
                );
            });
        }
        ui.painter().vline(
            side.right(),
            side.y_range(),
            Stroke::new(1.0, theme::BORDER),
        );
        // The chosen section.
        let body = Rect::from_min_max(
            pos2(side.right() + 1.0, top.y),
            pos2(top.x + full, side.bottom()),
        );
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body.shrink2(vec2(PADDING as f32, 14.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        body_ui.spacing_mut().item_spacing.y = 6.0;
        let chosen = *chosen;
        let inner = egui::ScrollArea::vertical()
            .id_salt("dialog section")
            .max_height(height)
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| {
                // Room for the scroll bar on the right.
                Frame::new()
                    .inner_margin(Margin {
                        right: 12,
                        ..Margin::ZERO
                    })
                    .show(ui, |ui| {
                        let added = add(ui, chosen);
                        focus::show_focused(ui);
                        added
                    })
                    .inner
            })
            .inner;
        ui.allocate_rect(
            Rect::from_min_size(top, vec2(full, side.height())),
            Sense::hover(),
        );
        inner
    }

    /// The footer: `note` on the left, quiet, and the buttons `add` puts
    /// in from the right (the main one first, see [`main_button`]).
    pub(crate) fn footer<R>(&mut self, note: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.footer_with(
            |ui| {
                if let Some(note) = note {
                    ui.label(
                        RichText::new(note)
                            .font(help_font())
                            .color(theme::TEXT_WEAK),
                    );
                }
            },
            add,
        )
    }

    /// The footer, with `left` drawing its left side (a button such as
    /// Restore standard, or a note) and `add` the buttons from the right.
    pub(crate) fn footer_with<R>(
        &mut self,
        left: impl FnOnce(&mut Ui),
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        line(self.ui);
        Frame::new()
            .fill(theme::HEADER)
            .inner_margin(Margin::symmetric(PADDING, 12))
            .corner_radius(CornerRadius {
                nw: 0,
                ne: 0,
                sw: 8,
                se: 8,
            })
            .show(self.ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.set_min_height(28.0);
                    left(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let added = add(ui);
                        focus::read_backwards(ui);
                        added
                    })
                    .inner
                })
                .inner
            })
            .inner
    }
}

/// A line across the window between its parts.
pub(crate) fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, theme::BORDER),
    );
}

/// The × in the title bar.
pub(crate) fn close_button(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr("Close window")));
    let color = if response.hovered() {
        ui.painter().rect_filled(rect, 4.0, theme::HOVER);
        theme::TEXT_STRONG
    } else {
        theme::TEXT_WEAK
    };
    let c = rect.center();
    let r = 5.0;
    let stroke = Stroke::new(1.5, color);
    if response.has_focus() {
        keyboard_frame(ui, rect);
    }
    ui.painter()
        .line_segment([c + vec2(-r, -r), c + vec2(r, r)], stroke);
    ui.painter()
        .line_segment([c + vec2(-r, r), c + vec2(r, -r)], stroke);
    response.on_hover_text(tr("Close (Esc)"))
}

/// One entry of a side list.
fn side_entry<S>(ui: &mut Ui, section: &Section<'_, S>, chosen: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            true,
            chosen,
            section.label.as_deref().unwrap_or(section.name),
        )
    });
    let painter = ui.painter();
    if chosen {
        let accent = theme::accent(ui.ctx()).colors();
        painter.rect_filled(rect, 5.0, accent.soft);
    } else if response.hovered() {
        painter.rect_filled(rect, 5.0, theme::HOVER.gamma_multiply(0.6));
    }
    let text = if chosen || response.hovered() {
        theme::TEXT_STRONG
    } else {
        theme::TEXT
    };
    let font = if chosen {
        theme::semibold(ui.ctx(), 12.5)
    } else {
        FontId::proportional(12.5)
    };
    painter.text(
        rect.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        section.name,
        font,
        text,
    );
    if let Some(badge) = &section.badge {
        let (word, color) = match badge {
            Badge::On => (tr("on"), ON),
            Badge::Off => (tr("off"), theme::TEXT_WEAK),
        };
        painter.text(
            rect.right_center() - vec2(10.0, 0.0),
            Align2::RIGHT_CENTER,
            word,
            FontId::proportional(11.0),
            color,
        );
    }
    response
}

/// A section heading inside a window, with a little space above it.
pub(crate) fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    let heading = ui.label(
        RichText::new(text)
            .font(heading_font(ui.ctx()))
            .color(theme::TEXT_STRONG),
    );
    focus::heading(&heading, 2);
}

/// A section heading with a word beside it ("On", "Off").
pub(crate) fn heading_with_pill(ui: &mut Ui, text: &str, on: bool) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let heading = ui.label(
            RichText::new(text)
                .font(heading_font(ui.ctx()))
                .color(theme::TEXT_STRONG),
        );
        focus::heading(&heading, 2);
        pill(ui, on);
    });
}

/// "On" in green or "Off" in grey, in a small rounded box.
pub(crate) fn pill(ui: &mut Ui, on: bool) -> Response {
    let (word, text, fill) = if on {
        (tr("On"), ON, Color32::from_rgb(0x1f, 0x3a, 0x2c))
    } else {
        (tr("Off"), theme::TEXT_WEAK, theme::FIELD)
    };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(8, 1))
        .show(ui, |ui| {
            ui.label(
                RichText::new(word)
                    .font(FontId::proportional(11.0))
                    .color(text),
            )
        })
        .inner
}

/// Help or a summary under a heading or a setting: quiet, smaller text.
pub(crate) fn help(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text.into())
                .font(help_font())
                .color(theme::TEXT_WEAK),
        )
        .wrap(),
    )
}

/// Something to be careful with, under what it is about: a warning sign
/// and the words, in the warning colour.
pub(crate) fn caution(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(format!("⚠ {}", text.into()))
                .font(help_font())
                .color(theme::WARNING),
        )
        .wrap(),
    )
}

/// A line between groups of settings.
pub(crate) fn divider(ui: &mut Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, Color32::from_rgb(0x30, 0x30, 0x30)),
    );
    ui.add_space(6.0);
}

/// A setting: `name` on the left, in a column as wide as every other
/// setting's name, and the control `add` draws on the right. Where the
/// control turns out wider than the room beside the name, the name goes on a
/// line of its own over it (decision 0370).
pub(crate) fn row<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let room = ui.available_width();
    // How wide the row was, if that was more than it had.
    let wide = ui.id().with(("row too wide", name));
    let wanted: f32 = ui.data(|d| d.get_temp(wide)).unwrap_or(0.0);
    if room < wanted {
        return row_over(ui, name, add);
    }
    let shown = row_beside(ui, name, add);
    let wanted = shown.response.rect.width();
    if wanted > room + 1.0 {
        ui.data_mut(|d| d.insert_temp(wide, wanted));
        ui.ctx().request_discard("a setting lies over the edge");
    }
    shown.inner
}

/// A [`row`] with the name on a line of its own.
pub(crate) fn row_over<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let name = ui.label(RichText::new(name).color(theme::TEXT_WEAK));
    ui.horizontal_wrapped(|ui| focus::named(ui, &name, add))
        .inner
}

fn row_beside<R>(
    ui: &mut Ui,
    name: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        let name = ui.allocate_ui_with_layout(
            vec2(NAME_WIDTH, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(NAME_WIDTH);
                ui.label(RichText::new(name).color(theme::TEXT_WEAK))
            },
        );
        // The control's own column, so long text wraps inside it.
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width());
            ui.horizontal_wrapped(|ui| focus::named(ui, &name.inner, add))
                .inner
        })
        .inner
    })
}

/// A row of two to four choices, side by side in one box; the chosen one
/// is lit. Gives back whether the choice changed. `choices` are each a
/// value, its name and what it means (shown when pointed at).
pub(crate) fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    choices: &[(T, &str, &str)],
) -> bool {
    segmented_called(ui, "", value, choices)
}

/// [`segmented`] with no words before it on its line: a screen reader is
/// told that they choose `label`.
pub(crate) fn segmented_called<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    choices: &[(T, &str, &str)],
) -> bool {
    let mut changed = false;
    let wide: f32 = (choices.iter())
        .map(|(_, name, _)| {
            let painter = ui.painter();
            let name = painter.layout_no_wrap(name.to_string(), segment_font(), theme::TEXT);
            name.size().x + 24.0 + 2.0
        })
        .sum();
    let stacked = wide + 4.0 > ui.available_width();
    Frame::new()
        .fill(theme::FIELD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            let mut names = |ui: &mut Ui| {
                for (choice, name, meaning) in choices {
                    let chosen = *value == *choice;
                    let response = segment(ui, name, chosen, Sense::click());
                    let response = if meaning.is_empty() {
                        response
                    } else {
                        response.on_hover_text(*meaning)
                    };
                    if response.clicked() && !chosen {
                        *value = *choice;
                        changed = true;
                    }
                }
                focus::choices(ui, label);
            };
            // Beside each other, or over each other where there isn't the
            // room.
            if stacked {
                ui.vertical(&mut names);
            } else {
                ui.horizontal(&mut names);
            }
        });
    changed
}

/// Every value of a type side by side, as [`segmented`] draws them, called
/// `label`: one stop for the keyboard, which is given back. `about` gives a
/// value's name and what it means.
pub(crate) fn choice_box<T: crate::settings::choices::Choice>(
    ui: &mut Ui,
    value: &mut T,
    label: &str,
    about: impl Fn(T) -> (&'static str, &'static str),
) -> Response {
    let shown = *value;
    let frame = Frame::new()
        .fill(theme::FIELD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                focus::part(ui, egui::accesskit::Role::RadioGroup, label);
                for choice in T::all() {
                    let (name, meaning) = about(*choice);
                    let mut response = segment(ui, name, *choice == shown, Sense::CLICK);
                    if !meaning.is_empty() {
                        response = response.on_hover_text(meaning);
                    }
                    if *choice == shown {
                        // Outlined, so it isn't told by its grey alone.
                        ui.painter().rect_stroke(
                            response.rect,
                            4.0,
                            Stroke::new(1.0, theme::OUTLINE),
                            StrokeKind::Inside,
                        );
                    }
                    if response.clicked() {
                        *value = *choice;
                    }
                }
            });
        });
    keyboard_stop(ui, frame.response.rect, label, about(shown).0)
}

/// Shows that `rect` has the keyboard, whoever put it there. (In whatever
/// is open over the app, [`crate::focus`] does it for all that don't.)
pub(crate) fn keyboard_frame(ui: &Ui, rect: Rect) {
    draw_keyboard_frame(ui.painter(), rect);
    focus::framed(ui.ctx());
}

/// The frame that shows where the keyboard is, everywhere the same.
pub(crate) fn draw_keyboard_frame(painter: &egui::Painter, rect: Rect) {
    let color = theme::accent(painter.ctx()).colors().light;
    painter.rect_stroke(rect, 5.0, Stroke::new(1.5, color), StrokeKind::Inside);
}

/// Somewhere for the keyboard to stop: the choices in `rect`, called
/// `label`, of which `chosen` is the one now.
pub(crate) fn keyboard_stop(ui: &mut Ui, rect: Rect, label: &str, chosen: &str) -> Response {
    let sense = if ui.is_enabled() {
        Sense::focusable_noninteractive()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.id().with(("choices", label)), sense);
    focus::tell_choice(&response, ui.is_enabled(), label, chosen);
    response
}

/// The font of a [`segment`]'s name.
fn segment_font() -> FontId {
    FontId::proportional(12.5)
}

/// One choice of a [`segmented`] row, which `sense`s clicks, and the
/// keyboard if it is a stop of its own.
fn segment(ui: &mut Ui, name: &str, chosen: bool, sense: Sense) -> Response {
    let font = segment_font();
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_string(), font.clone(), theme::TEXT);
    let size = vec2(galley.size().x + 24.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, enabled, chosen, name));
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(rect, 4.0, Color32::from_rgb(0x3d, 0x3d, 0x3d));
    } else if response.hovered() && enabled {
        painter.rect_filled(rect, 4.0, Color32::from_rgb(0x2c, 0x2c, 0x2c));
    }
    let color = if !enabled {
        theme::TEXT_WEAK.gamma_multiply(0.6)
    } else if chosen || response.hovered() {
        theme::TEXT_STRONG
    } else {
        theme::TEXT_WEAK
    };
    painter.text(rect.center(), Align2::CENTER_CENTER, name, font, color);
    response
}

/// A drop-down list: a box `width` wide showing `chosen` (and a quiet
/// `hint` on its right, such as the file type); a click opens a list that
/// `add` fills with [`drop_down_entry`]s. `label` names it for screen
/// readers.
pub(crate) fn drop_down(
    ui: &mut Ui,
    label: &str,
    chosen: &str,
    hint: &str,
    width: f32,
    add: impl FnOnce(&mut Ui),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    focus::tell_choice(&response, ui.is_enabled(), label, chosen);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let painter = ui.painter();
    let border = if response.hovered() || open {
        Color32::from_rgb(0x4a, 0x4a, 0x4a)
    } else {
        theme::BORDER
    };
    painter.rect(
        rect,
        5.0,
        theme::FIELD,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    painter.text(
        rect.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        chosen,
        FontId::proportional(12.5),
        theme::TEXT_STRONG,
    );
    // A small chevron, and the hint before it.
    let c = rect.right_center() - vec2(14.0, 0.0);
    let stroke = Stroke::new(1.3, theme::TEXT_WEAK);
    painter.line_segment([c + vec2(-3.5, -1.5), c + vec2(0.0, 2.0)], stroke);
    painter.line_segment([c + vec2(0.0, 2.0), c + vec2(3.5, -1.5)], stroke);
    if !hint.is_empty() {
        painter.text(
            c - vec2(12.0, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::proportional(11.0),
            theme::TEXT_WEAK,
        );
    }
    egui::Popup::menu(&response)
        .width(width)
        .show_with_keys(|ui| {
            ui.set_min_width(width - 12.0);
            add(ui);
        });
    response
}

/// One entry of a [`drop_down`]'s list: `name`, with `hint` on its right.
pub(crate) fn drop_down_entry(ui: &mut Ui, chosen: bool, name: &str, hint: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, chosen, name));
    if chosen {
        focus::offer(ui, &response, true);
    }
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(rect, 4.0, Color32::from_rgb(0x3d, 0x3d, 0x3d));
    } else if response.hovered() {
        painter.rect_filled(rect, 4.0, theme::HOVER);
    }
    if response.has_focus() {
        keyboard_frame(ui, rect);
    }
    painter.text(
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(12.5),
        if chosen || response.hovered() {
            theme::TEXT_STRONG
        } else {
            theme::TEXT
        },
    );
    painter.text(
        rect.right_center() - vec2(8.0, 0.0),
        Align2::RIGHT_CENTER,
        hint,
        FontId::proportional(11.0),
        theme::TEXT_WEAK,
    );
    response
}

/// A switch in a small rounded box, for things a file includes.
pub(crate) fn chip(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    Frame::new()
        .fill(Color32::from_rgb(0x2c, 0x2c, 0x2c))
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(8, 1))
        .show(ui, |ui| ui.checkbox(on, name))
        .inner
}

/// A value fixed by a choice made elsewhere (a preset), with a small lock
/// before it.
pub(crate) fn locked(ui: &mut Ui, text: &str) -> Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
        let painter = ui.painter();
        let body = Rect::from_center_size(rect.center() + vec2(0.0, 2.0), vec2(9.0, 7.0));
        painter.rect_filled(body, 1.5, theme::TEXT_WEAK);
        painter.circle_stroke(
            pos2(body.center().x, body.top()),
            3.0,
            Stroke::new(1.3, theme::TEXT_WEAK),
        );
        painter.rect_filled(
            Rect::from_min_size(pos2(body.left(), body.top() - 0.5), vec2(9.0, 1.5)),
            0.0,
            theme::TEXT_WEAK,
        );
        ui.label(RichText::new(text).color(theme::TEXT))
    })
    .inner
}

/// A path or place, in a box with a folder before it.
pub(crate) fn place(ui: &mut Ui, text: &str) -> Response {
    Frame::new()
        .fill(theme::FIELD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, 12.0), Sense::hover());
                let stroke = Stroke::new(1.2, theme::TEXT_WEAK);
                let r = rect.shrink2(vec2(1.0, 1.5));
                ui.painter().rect_stroke(
                    Rect::from_min_max(pos2(r.left(), r.top() + 2.0), r.max),
                    1.5,
                    stroke,
                    StrokeKind::Middle,
                );
                ui.painter().line_segment(
                    [pos2(r.left(), r.top() + 2.0), pos2(r.left() + 4.0, r.top())],
                    stroke,
                );
                ui.add(egui::Label::new(RichText::new(text).color(theme::TEXT)).truncate())
            })
            .inner
        })
        .inner
}

/// Numbers side by side, each in a box with a word under it ("3
/// objects").
pub(crate) fn tiles(ui: &mut Ui, numbers: &[(String, &str)]) {
    let gap = 8.0;
    let count = numbers.len().max(1) as f32;
    let width = ((ui.available_width() - gap * (count - 1.0)) / count).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (value, word) in numbers {
            Frame::new()
                .fill(theme::FIELD)
                .corner_radius(CornerRadius::same(5))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(value)
                                .font(theme::semibold(ui.ctx(), 17.0))
                                .color(theme::TEXT_STRONG),
                        );
                        ui.label(
                            RichText::new(*word)
                                .font(help_font())
                                .color(theme::TEXT_WEAK),
                        );
                    });
                });
        }
    });
}

/// The window's main button, in the accent colour: Export…, Save. Put it
/// in a footer first, so it sits on the right.
pub(crate) fn main_button(ui: &mut Ui, text: &str) -> Response {
    let accent = theme::accent(ui.ctx()).colors();
    let button = ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(theme::semibold(ui.ctx(), 12.5))
                .color(Color32::WHITE),
        )
        .fill(theme::behind_white(accent.fill))
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(5))
        .min_size(vec2(84.0, 28.0)),
    );
    focus::offer(ui, &button, false);
    button
}

/// The button of a question that changes nothing, where its main button
/// is better thought over: the keyboard is on it as the question opens, so
/// `Enter` pressed too soon does no harm.
pub(crate) fn safe_button(ui: &mut Ui, text: &str) -> Response {
    let button = plain_button(ui, text);
    focus::offer(ui, &button, true);
    button
}

/// Any other button in a footer: Cancel, Close.
pub(crate) fn plain_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(text)
            .fill(Color32::from_rgb(0x2e, 0x2e, 0x2e))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a)))
            .corner_radius(CornerRadius::same(5))
            .min_size(vec2(72.0, 28.0)),
    )
}

/// Whether Enter or Esc was pressed for a window's buttons this frame
/// (not while typing in a field): `(enter, escape)`. Both are taken, so
/// nothing else acts on them too. With the keyboard on something in the
/// window, Enter is that thing's.
pub(crate) fn enter_or_escape(ctx: &egui::Context) -> (bool, bool) {
    if focus::in_use(ctx) || egui::Popup::is_any_open(ctx) {
        return (false, false);
    }
    // The Enter that ended typing in a field has done its work: by now the
    // field has let go of the keyboard, and it pressed the button too.
    let now = ctx.cumulative_frame_nr();
    let typed = ctx.data(|d| d.get_temp::<u64>(typed_enter_id())) == Some(now);
    ctx.input_mut(|i| {
        (
            !typed && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
        )
    })
}

fn typed_enter_id() -> Id {
    Id::new("enter typed in a field")
}

/// Esc and Enter pressed this frame while a window that takes them is open,
/// kept from everything drawn and asked before it: Esc in Paint mode left
/// the mode with Settings open over it.
pub(crate) struct HeldForWindow(Vec<egui::Event>);

impl HeldForWindow {
    /// Takes them out of the input, when `open`.
    pub(crate) fn hold(ctx: &egui::Context, open: bool) -> Self {
        if open && focus::in_use(ctx) {
            // An Enter now ends typing in a field, and is no more than that.
            let now = ctx.cumulative_frame_nr();
            ctx.data_mut(|d| d.insert_temp(typed_enter_id(), now));
        }
        let theirs = |e: &egui::Event| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Escape | egui::Key::Enter,
                    pressed: true,
                    ..
                }
            )
        };
        if !open || !ctx.input(|i| i.events.iter().any(theirs)) {
            return Self(Vec::new());
        }
        Self(ctx.input_mut(|i| {
            let (held, rest) = std::mem::take(&mut i.events).into_iter().partition(theirs);
            i.events = rest;
            held
        }))
    }

    /// Puts them back, for the window.
    pub(crate) fn give_back(self, ctx: &egui::Context) {
        if !self.0.is_empty() {
            ctx.input_mut(|i| i.events.extend(self.0));
        }
    }
}

/// How the app's menus look: roomier rows than egui's own, with the same
/// clear background.
pub(crate) fn menu_style(style: &mut egui::Style) {
    egui::containers::menu::menu_style(style);
    style.spacing.button_padding = vec2(8.0, 4.0);
    style.spacing.item_spacing.y = 1.0;
}

/// The menu bars' setting: their menus look as [`menu_style`] says.
pub(crate) fn menu_config() -> egui::containers::menu::MenuConfig {
    egui::containers::menu::MenuConfig::new().style(menu_style)
}

/// The narrowest a menu is, so shortcuts sit well apart from the names.
pub(crate) const MENU_WIDTH: f32 = 210.0;

/// How tall a menu opened from `ui` may be, in points: to the window's
/// foot below a menu bar, or nearly the whole window for a list inside a
/// menu (it moves up to fit) and where a bar sits too low.
fn menu_room(ui: &Ui) -> f32 {
    /// The menu's own frame and a little air.
    const AIR: f32 = 24.0;
    let screen = ui.ctx().content_rect();
    let below = screen.bottom() - ui.min_rect().bottom() - AIR;
    if ui.layout().is_horizontal() && below > screen.height() * 0.4 {
        below
    } else {
        (screen.height() - AIR).max(100.0)
    }
}

/// What a pop-up or a right click's menu holds: it scrolls in a window too
/// low for all of it (decision 0370).
pub(crate) fn scrolls_when_low<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    const LOW: f32 = 500.0;
    let tall = ui.ctx().content_rect().height();
    if tall > LOW {
        return add(ui);
    }
    // (A little more than the lists have that scroll by themselves, so that
    // only one of the two ever does.)
    let room = (tall - 22.0).max(80.0);
    ui.set_max_height(room);
    egui::ScrollArea::vertical()
        .max_height(room)
        .show(ui, add)
        .inner
}

/// A menu on a menu bar (or a submenu): `ui.menu_button`, at least
/// [`MENU_WIDTH`] wide. One taller than the window has room for scrolls,
/// so its last entries can always be reached. In a row of menus too long for
/// its line, the last ones are in the list behind » ([`crate::overflow`]).
pub(crate) fn menu<R>(
    ui: &mut Ui,
    title: impl Into<egui::WidgetText>,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let title: egui::WidgetText = title.into();
    let wide = crate::overflow::menu_width(ui, title.text());
    if !crate::overflow::has_room(ui, wide) {
        // (In the list behind » instead, or on the line.)
        let nowhere = Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO);
        let id = ui.id().with(("no room", title.text()));
        let response = ui.interact(nowhere, id, Sense::hover());
        return egui::InnerResponse::new(None, response);
    }
    let room = menu_room(ui);
    let inside = egui::containers::menu::is_in_menu(ui);
    let menu = ui.menu_button(title, |ui| {
        if inside {
            // Opened with a key, the keyboard goes in.
            focus::keep(ui, focus::Kind::PopUp);
        }
        ui.set_min_width(MENU_WIDTH);
        // (A new popup starts out 400 points tall at most otherwise.)
        ui.set_max_height(room);
        egui::ScrollArea::vertical()
            .max_height(room)
            .show(ui, |ui| {
                ui.set_min_width(MENU_WIDTH);
                add(ui)
            })
            .inner
    });
    focus::tell_menu(&menu.response);
    menu
}

/// A list inside a menu whose settings can be changed one after another: it
/// stays open until the click after.
pub(crate) fn menu_that_stays<R>(
    ui: &mut Ui,
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let stays = menu_config().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let room = menu_room(ui);
    let (button, shown) = egui::containers::menu::SubMenuButton::new(title)
        .config(stays)
        .ui(ui, |ui| {
            focus::keep(ui, focus::Kind::PopUp);
            ui.set_max_height(room);
            egui::ScrollArea::vertical()
                .max_height(room)
                .show(ui, |ui| {
                    ui.set_min_width(MENU_WIDTH);
                    add(ui)
                })
                .inner
        });
    focus::tell_menu(&button);
    shown.map(|shown| shown.inner)
}
