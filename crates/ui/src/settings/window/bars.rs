//! The window's frame: its title bar with the search field, the pages in the
//! side list (or one button, where it is narrow), and its foot.

use super::*;
use crate::focus::{InSight, When, WithKeys};

impl SettingsWindow {
    /// Everything in the window's `rect`.
    pub(super) fn parts(&mut self, ui: &mut Ui, rect: Rect, shown: &mut Shown<'_>) {
        let folded = rect.width() < FOLDS_UNDER;
        let line = |ui: &Ui, y: f32| {
            let stroke = Stroke::new(1.0, theme::BORDER);
            ui.painter().hline(rect.x_range(), y, stroke);
        };
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE_HEIGHT));
        let foot = Rect::from_min_max(pos2(rect.min.x, rect.max.y - FOOT), rect.max);
        let middle = Rect::from_min_max(head.left_bottom(), foot.right_top());
        let bar = |ui: &Ui, at: Rect, top: u8, bottom: u8| {
            let corners = egui::CornerRadius {
                nw: top,
                ne: top,
                sw: bottom,
                se: bottom,
            };
            ui.painter().rect_filled(at, corners, theme::HEADER);
        };
        bar(ui, head, 8, 0);
        bar(ui, foot, 0, 8);
        self.head(ui, head, folded, shown);
        let body = if folded {
            middle
        } else {
            let side = Rect::from_min_size(middle.min, vec2(dialog::SIDE_WIDTH, middle.height()));
            self.side(ui, side, shown);
            let stroke = Stroke::new(1.0, theme::BORDER);
            ui.painter().vline(side.right(), side.y_range(), stroke);
            Rect::from_min_max(side.right_top(), middle.max)
        };
        self.body(ui, body, folded, shown);
        self.foot(ui, foot, shown);
        line(ui, head.bottom());
        line(ui, foot.top());
    }

    /// The title, the field, the Changed switch and the ×.
    pub(super) fn head(&mut self, ui: &mut Ui, rect: Rect, folded: bool, shown: &mut Shown<'_>) {
        let inside = rect.shrink2(vec2(18.0, 0.0));
        let left = if folded {
            inside.left()
        } else {
            ui.painter().text(
                inside.left_center(),
                Align2::LEFT_CENTER,
                tr(SETTINGS_TITLE),
                dialog::title_font(ui.ctx()),
                theme::TEXT_STRONG,
            );
            let title = Rect::from_min_size(inside.min, vec2(120.0, rect.height()));
            ui.interact(title, ui.id().with("title"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, tr(SETTINGS_TITLE)));
            rect.left() + dialog::SIDE_WIDTH + GUTTER
        };
        let changed = pages::rows()
            .filter(|(_, _, row)| shown.settings.is_changed(row.id()))
            .count();
        // From the left, as the keyboard goes: the field, the switch, the ×.
        let chip_width = 118.0;
        let field_right = inside.right() - 24.0 - 12.0 - chip_width - 12.0;
        let wide = (field_right - left).clamp(60.0, 330.0);
        let field = Rect::from_min_size(pos2(left, rect.center().y - 15.0), vec2(wide, 30.0));
        self.field(ui, field, shown);
        let chip = Rect::from_min_size(
            pos2(field.right() + 12.0, rect.center().y - 13.0),
            vec2(chip_width, 26.0),
        );
        if changed_switch(ui, chip, self.changed_only, changed).clicked() {
            self.changed_only = !self.changed_only;
            self.question = None;
        }
        let mut last = child(ui, inside, Layout::right_to_left(Align::Center));
        if dialog::close_button(&mut last).clicked() {
            self.close();
        }
    }

    pub(super) fn field(&mut self, ui: &mut Ui, rect: Rect, shown: &mut Shown<'_>) {
        let id = Id::new("search settings");
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if focused {
            theme::accent(ui.ctx()).colors().light
        } else {
            theme::BORDER
        };
        ui.painter().rect(
            rect,
            5.0,
            theme::FIELD,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let c = pos2(rect.left() + 15.0, rect.center().y - 1.0);
        let stroke = Stroke::new(1.4, theme::TEXT_WEAK);
        ui.painter().circle_stroke(c, 4.2, stroke);
        ui.painter()
            .line_segment([c + vec2(3.1, 3.1), c + vec2(6.5, 6.5)], stroke);
        let text = Rect::from_min_max(
            pos2(rect.left() + 28.0, rect.top() + 4.0),
            pos2(rect.right() - 28.0, rect.bottom() - 4.0),
        );
        let edit = egui::TextEdit::singleline(&mut self.query)
            .id(id)
            .frame(egui::Frame::NONE)
            .hint_text(RichText::new(tr(SEARCH)).color(theme::TEXT_WEAK))
            .vertical_align(Align::Center)
            .desired_width(text.width());
        let response = ui.put(text, edit);
        response
            .widget_info(|| WidgetInfo::text_edit(true, String::new(), &self.query, tr(SEARCH)));
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_label(tr(SEARCH)));
        if response.changed() {
            self.question = None;
            shown.query = Query::new(&self.query);
        }
        if self.goto == Some(Goto::Field) {
            self.goto = None;
            response.request_focus();
        }
        self.in_field = ui.memory(|m| m.has_focus(id));
        if !self.query.is_empty() {
            let clear = Rect::from_center_size(
                pos2(rect.right() - 15.0, rect.center().y),
                vec2(24.0, 24.0),
            );
            let response = ui.interact(clear, id.with("clear"), Sense::CLICK);
            response.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, true, tr("Clear the search"))
            });
            let color = if response.hovered() {
                theme::TEXT_STRONG
            } else {
                theme::TEXT_WEAK
            };
            let stroke = Stroke::new(1.3, color);
            let c = clear.center();
            for s in [-1.0, 1.0] {
                let r = vec2(3.5, 3.5 * s);
                ui.painter().line_segment([c - r, c + r], stroke);
            }
            if response.on_hover_text(tr("Clear the search")).clicked() {
                self.query.clear();
                shown.query = Query::default();
                self.goto = Some(Goto::Field);
            }
        }
    }

    /// The pages in their groups.
    pub(super) fn side(&mut self, ui: &mut Ui, rect: Rect, shown: &mut Shown<'_>) {
        let searching = self.searching(shown);
        let found = if searching {
            self.found(shown)
        } else {
            Vec::new()
        };
        let mut chosen = None;
        let mut ui = child(
            ui,
            rect.shrink2(vec2(8.0, 6.0)),
            Layout::top_down_justified(Align::Min),
        );
        egui::ScrollArea::vertical()
            .id_salt("settings pages")
            .auto_shrink([false, false])
            .show_in_sight(&mut ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut entry = |ui: &mut Ui, page: Page, name: &'static str| {
                    let number = if searching {
                        found.iter().filter(|(p, ..)| p.page == page).count()
                    } else {
                        changed_on(page, shown.settings)
                    };
                    let look = Entry {
                        name: tr(name),
                        number,
                        found: searching,
                        chosen: !searching && self.page == page,
                        dim: searching && number == 0,
                    };
                    let response = look.show(ui);
                    if response.clicked() {
                        chosen = Some(page);
                    }
                    if look.chosen {
                        self.keys_in_side(ui, &response, &mut chosen);
                    }
                };
                for (group, pages) in pages::GROUPS {
                    ui.add_space(8.0);
                    let small = theme::semibold(ui.ctx(), 11.0);
                    let quiet = group_heading_colour();
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(RichText::new(tr(group)).font(small).color(quiet));
                    });
                    ui.add_space(3.0);
                    for page in *pages {
                        entry(ui, page.page, page.name);
                    }
                }
                ui.add_space(6.0);
                let y = ui.cursor().min.y;
                ui.painter().hline(
                    ui.max_rect().x_range().shrink(4.0),
                    y,
                    Stroke::new(1.0, theme::BORDER),
                );
                ui.add_space(6.0);
                entry(ui, Page::Project, pages::PROJECT);
            });
        if let Some(page) = chosen {
            self.go_to_page(page);
        }
    }

    pub(super) fn go_to_page(&mut self, page: Page) {
        self.page = page;
        self.query.clear();
        self.changed_only = false;
        self.question = None;
    }

    /// `Up` and `Down` on the chosen page go to the one above and below.
    pub(super) fn keys_in_side(&mut self, ui: &Ui, response: &Response, chosen: &mut Option<Page>) {
        if self.goto == Some(Goto::Side) {
            self.goto = None;
            response.request_focus();
        }
        if !response.has_focus() {
            return;
        }
        hold_arrows(ui, response.id);
        dialog::keyboard_frame(ui, response.rect);
        let by = arrows(ui, Key::ArrowUp, Key::ArrowDown);
        if by == 0 {
            return;
        }
        let every: Vec<Page> = pages::all()
            .map(|p| p.page)
            .chain([Page::Project])
            .collect();
        let now = every.iter().position(|p| *p == self.page).unwrap_or(0);
        let next = (now as i32 + by).clamp(0, every.len() as i32 - 1) as usize;
        *chosen = Some(every[next]);
        self.goto = Some(Goto::Side);
    }

    /// The page, or what is found.
    pub(super) fn body(&mut self, ui: &mut Ui, rect: Rect, folded: bool, shown: &mut Shown<'_>) {
        let searching = self.searching(shown);
        let mut ui = child(ui, rect, Layout::top_down(Align::Min));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.y = 0.0;
        if folded && !searching {
            self.page_list(&mut ui, shown);
        }
        egui::ScrollArea::vertical()
            .id_salt(("settings page", (!searching).then_some(self.page as u32)))
            .auto_shrink([false, false])
            .show_in_sight(&mut ui, |ui| {
                // Even air on both sides, the dots in the left one.
                let inside = egui::Margin {
                    left: 2,
                    right: 14,
                    top: if folded && !searching { 0 } else { 12 },
                    bottom: 16,
                };
                egui::Frame::new().inner_margin(inside).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(mut ticks) = self.question {
                        self.ask_everything(ui, &mut ticks, shown);
                    } else if searching {
                        self.results(ui, shown);
                    } else {
                        self.page(ui, folded, shown);
                    }
                });
            });
    }

    /// The side list as one button, where there is no room for it.
    pub(super) fn page_list(&mut self, ui: &mut Ui, shown: &mut Shown<'_>) {
        let mut chosen = None;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(GUTTER);
            let width = (ui.available_width() - 52.0).max(80.0);
            let name = tr(pages::name(self.page));
            let list = dialog::drop_down(ui, tr("Page"), name, "", width, |ui| {
                let every = pages::all().map(|p| p.page).chain([Page::Project]);
                for page in every {
                    let hint = match changed_on(page, shown.settings) {
                        0 => String::new(),
                        n => n.to_string(),
                    };
                    let name = tr(pages::name(page));
                    if dialog::drop_down_entry(ui, page == self.page, name, &hint).clicked() {
                        chosen = Some(page);
                        ui.close();
                    }
                }
            });
            if list.has_focus() {
                dialog::keyboard_frame(ui, list.rect);
            }
            self.page_menu(ui, shown);
        });
        ui.add_space(4.0);
        if let Some(page) = chosen {
            self.go_to_page(page);
        }
    }

    /// The ··· with what can be done with the whole page.
    pub(super) fn page_menu(&mut self, ui: &mut Ui, shown: &mut Shown<'_>) {
        let (rect, button) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
        let name = tr("More for this page");
        button.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        let color = if button.hovered() || button.has_focus() {
            ui.painter().rect_filled(rect, 4.0, theme::HOVER);
            theme::TEXT_STRONG
        } else {
            theme::TEXT_WEAK
        };
        for x in [-6.0, 0.0, 6.0] {
            ui.painter()
                .circle_filled(rect.center() + vec2(x, 0.0), 1.7, color);
        }
        if button.has_focus() {
            dialog::keyboard_frame(ui, rect);
        }
        let button = button.on_hover_text(name);
        Popup::menu(&button).show_with_keys(|ui| {
            let page = pages::of(self.page);
            if let Some(page) = page {
                let ids: Vec<&'static str> = page
                    .sections
                    .iter()
                    .filter(|s| !s.repeats)
                    .flat_map(|s| s.rows.iter())
                    .filter(|r| r.in_window() && shown.settings.is_changed(r.id()))
                    .map(|r| r.id())
                    .collect();
                let back = ui.add_when(
                    !ids.is_empty(),
                    tr("Everything on this page is standard already"),
                    egui::Button::new(tr(PAGE_BACK)),
                );
                if back.clicked() {
                    let said = crate::trf!("{}: back to standard", tr(page.name));
                    self.put_back(&ids, said, shown.settings);
                    ui.close();
                }
            }
            if ui.button(tr(EVERYTHING_BACK)).clicked() {
                self.question = Some(Ticks::default());
                ui.close();
            }
            ui.separator();
            if ui
                .button(tr("Settings in the manual"))
                .on_hover_text(tr("Opens in your web browser"))
                .clicked()
            {
                shown.asks.push(Ask::Manual);
                ui.close();
            }
        });
    }

    /// Undo with what it takes back, and Done.
    pub(super) fn foot(&mut self, ui: &mut Ui, rect: Rect, shown: &mut Shown<'_>) {
        let inside = rect.shrink2(vec2(18.0, 0.0));
        let mut ui = child(ui, inside, Layout::left_to_right(Align::Center));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.x = 12.0;
        let undo = ui
            .show_when(!self.steps.is_empty(), tr("Nothing to undo"), |ui| {
                dialog::plain_button(ui, tr("Undo"))
            })
            .inner
            .on_hover_text(tr(
                "Take back the last change made in this window, one by one to when it was opened \
                 (Ctrl + Z)",
            ));
        // (The app has an Undo of its own.)
        undo.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, !self.steps.is_empty(), tr(UNDO))
        });
        if undo.has_focus() {
            dialog::keyboard_frame(ui, undo.rect);
        }
        if undo.clicked() {
            self.undo(shown.settings, shown.project);
        }
        let room = (ui.available_width() - 100.0).max(0.0);
        if let Some(step) = self.steps.last()
            && room > 60.0
        {
            let said = RichText::new(&step.said)
                .font(dialog::help_font())
                .color(theme::TEXT_WEAK);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(said).truncate());
            });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let done = dialog::main_button(ui, tr("Done"))
                .on_hover_text(tr("Changes apply as you make them"));
            if done.has_focus() {
                dialog::keyboard_frame(ui, done.rect);
            }
            if done.clicked() {
                self.close();
            }
        });
    }
}
