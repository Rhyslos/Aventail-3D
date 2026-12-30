//! The small parts the window is made of.

use super::*;

/// How many settings on `page` have been changed.
pub(super) fn changed_on(page: Page, settings: &Settings) -> usize {
    let sections = pages::of(page).into_iter().flat_map(|p| p.sections);
    sections
        .filter(|s| !s.repeats)
        .flat_map(|s| s.rows)
        .filter(|row| settings.is_changed(row.id()))
        .count()
}

/// A page in the side list.
pub(super) struct Entry<'a> {
    pub(super) name: &'a str,
    /// How many of its settings are changed, or found.
    pub(super) number: usize,
    pub(super) found: bool,
    pub(super) chosen: bool,
    pub(super) dim: bool,
}

impl Entry<'_> {
    pub(super) fn show(&self, ui: &mut Ui) -> Response {
        // One stop for the keyboard: the page shown.
        let sense = if self.chosen {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), sense);
        response.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::SelectableLabel,
                true,
                self.chosen,
                crate::trf!("Settings page: {}", self.name),
            )
        });
        if self.number > 0 {
            let said = if self.found {
                crate::trf!("{} found", self.number)
            } else {
                crate::trf!("{} changed", self.number)
            };
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(said));
        }
        let accent = theme::accent(ui.ctx()).colors();
        let bright = self.chosen || response.hovered();
        if self.chosen {
            ui.painter().rect_filled(rect, 5.0, accent.soft);
        } else if response.hovered() {
            let fill = theme::HOVER.gamma_multiply(0.6);
            ui.painter().rect_filled(rect, 5.0, fill);
        }
        let (font, color) = match (self.chosen, bright, self.dim) {
            (true, ..) => (theme::semibold(ui.ctx(), 12.5), theme::TEXT_STRONG),
            (_, true, _) => (FontId::proportional(12.5), theme::TEXT_STRONG),
            (_, _, true) => (FontId::proportional(12.5), theme::TEXT_WEAK),
            _ => (FontId::proportional(12.5), theme::TEXT),
        };
        let at = rect.left_center() + vec2(10.0, 0.0);
        ui.painter()
            .text(at, Align2::LEFT_CENTER, self.name, font, color);
        if self.number > 0 {
            ui.painter().text(
                rect.right_center() - vec2(9.0, 0.0),
                Align2::RIGHT_CENTER,
                self.number,
                FontId::proportional(11.5),
                accent.text,
            );
        }
        response
    }
}

/// What opens and closes the seldom changed settings: More under a
/// section's rows, or the heading of a section that has no others.
pub(super) struct Fold<'a> {
    pub(super) name: &'a str,
    pub(super) count: usize,
    pub(super) open: bool,
    pub(super) heading: bool,
    /// Whether something in it, not seen now, has been changed.
    pub(super) dot: bool,
}

impl Fold<'_> {
    pub(super) fn show(&self, ui: &mut Ui) -> Response {
        let (font, color) = if self.heading {
            (dialog::heading_font(ui.ctx()), theme::TEXT_STRONG)
        } else {
            (FontId::proportional(12.5), theme::TEXT_WEAK)
        };
        let text = if self.open && !self.heading {
            self.name.to_string()
        } else {
            format!("{} ({})", self.name, self.count)
        };
        let laid = ui.painter().layout_no_wrap(text.clone(), font, color);
        let size = vec2(GUTTER + 16.0 + laid.size().x + 8.0, 26.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::CollapsingHeader, true, self.open, &text)
        });
        if self.dot {
            let said = tr("Something in it is changed").to_string();
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(said));
        }
        let color = if response.hovered() {
            theme::TEXT_STRONG
        } else {
            color
        };
        let c = rect.left_center() + vec2(GUTTER + 4.5, 0.0);
        let stroke = Stroke::new(1.4, color);
        let points = if self.open {
            [vec2(-3.5, -1.5), vec2(0.0, 2.0), vec2(3.5, -1.5)]
        } else {
            [vec2(-1.5, -3.5), vec2(2.0, 0.0), vec2(-1.5, 3.5)]
        };
        ui.painter()
            .line_segment([c + points[0], c + points[1]], stroke);
        ui.painter()
            .line_segment([c + points[1], c + points[2]], stroke);
        let at = pos2(rect.left() + GUTTER + 16.0, c.y - laid.size().y / 2.0);
        ui.painter()
            .galley_with_override_text_color(at, laid, color);
        if self.dot {
            let accent = theme::accent(ui.ctx()).colors();
            let dot = rect.left_center() + vec2(11.0, 0.0);
            ui.painter().circle_filled(dot, 3.6, accent.light);
        }
        if response.has_focus() {
            if response.gained_focus() {
                ui.scroll_to_rect(rect.expand2(vec2(0.0, 24.0)), None);
            }
            let inside = Rect::from_min_max(pos2(rect.left() + GUTTER - 4.0, rect.top()), rect.max);
            dialog::keyboard_frame(ui, inside);
        }
        response
    }
}

/// The Changed switch, a rounded box with how many settings are.
pub(super) fn changed_switch(ui: &mut Ui, rect: Rect, on: bool, count: usize) -> Response {
    let response = ui.interact(rect, ui.id().with("changed only"), Sense::click());
    response.widget_info(|| {
        let name = crate::trf!("{} ({})", tr(CHANGED), count);
        WidgetInfo::selected(WidgetType::Checkbox, true, on, name)
    });
    let accent = theme::accent(ui.ctx()).colors();
    let (fill, border) = if on {
        (accent.soft, accent.light)
    } else if response.hovered() || response.has_focus() {
        (theme::HOVER, theme::TEXT_WEAK)
    } else {
        (theme::PALETTE, theme::OUTLINE)
    };
    let stroke = Stroke::new(1.0, border);
    ui.painter()
        .rect(rect, rect.height() / 2.0, fill, stroke, StrokeKind::Inside);
    let color = if on { theme::TEXT_STRONG } else { theme::TEXT };
    if response.has_focus() {
        dialog::keyboard_frame(ui, rect.expand(2.0));
    }
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::proportional(12.5);
    if on {
        job.append("✓ ", 0.0, egui::TextFormat::simple(font.clone(), color));
    }
    job.append(
        tr(CHANGED),
        0.0,
        egui::TextFormat::simple(font.clone(), color),
    );
    let quiet = if count > 0 {
        accent.text
    } else {
        theme::TEXT_WEAK
    };
    let number = count.to_string();
    job.append(&number, 7.0, egui::TextFormat::simple(font, quiet));
    let laid = ui.painter().layout_job(job);
    let at = rect.center() - laid.size() / 2.0;
    ui.painter().galley(at, laid, color);
    response.on_hover_text(tr("Show only the settings you have changed"))
}

/// A `Ui` in `rect`, laid out as `layout` says.
pub(super) fn child(ui: &mut Ui, rect: Rect, layout: Layout) -> Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
}

/// Keeps the arrow keys for what has the keyboard, `id`: egui would move
/// the keyboard with them.
pub(super) fn hold_arrows(ui: &Ui, id: Id) {
    let ours = egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, ours));
}

/// How often `more` was pressed this frame, less how often `less` was; with
/// `Shift`, ten for each. The presses are taken.
pub(super) fn arrows(ui: &Ui, less: Key, more: Key) -> i32 {
    ui.input_mut(|i| {
        let mut taken = |mods, key| i.count_and_consume_key(mods, key) as i32;
        let far = taken(Modifiers::SHIFT, more) - taken(Modifiers::SHIFT, less);
        let near = taken(Modifiers::NONE, more) - taken(Modifiers::NONE, less);
        10 * far + near
    })
}

/// A section's heading.
pub(super) fn heading(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(GUTTER);
        let font = dialog::heading_font(ui.ctx());
        let words = ui.label(RichText::new(text).font(font).color(theme::TEXT_STRONG));
        crate::focus::heading(&words, 2);
    });
}

/// Quiet words under rows.
pub(super) fn note(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(GUTTER);
        ui.vertical(|ui| dialog::help(ui, text));
    });
    ui.add_space(2.0);
}

/// Where something is, to select and copy.
pub(super) fn path(ui: &mut Ui, path: &Path) {
    ui.horizontal(|ui| {
        ui.add_space(GUTTER);
        ui.vertical(|ui| {
            let text = RichText::new(path.display().to_string()).monospace();
            ui.add(egui::Label::new(text.size(12.0)).selectable(true).wrap());
        });
    });
}

/// The colour of the groups' names in the side list: quieter than the
/// pages', and still easy to read.
pub(in crate::settings) fn group_heading_colour() -> Color32 {
    let quiet = theme::PANEL.lerp_to_gamma(theme::TEXT_WEAK, 0.88);
    Color32::from_rgb(quiet.r(), quiet.g(), quiet.b())
}
