//! One setting: its dot, its name with what it says, its control, and the keys
//! on it.

use super::*;
use crate::focus::{RightClickMenu, When};

impl SettingsWindow {
    /// One setting: its dot, its name with what it says under it, and its
    /// control.
    pub(super) fn row(
        &mut self,
        ui: &mut Ui,
        page: Page,
        row: &'static dyn Row,
        says: bool,
        shown: &mut Shown<'_>,
    ) {
        let id = row.id();
        let project = page == Page::Project;
        let works = row.works(if project {
            shown.project
        } else {
            shown.settings
        });
        let changed = !project && shown.settings.is_changed(id);
        let before = if project {
            shown.project.clone()
        } else {
            shown.settings.clone()
        };
        self.keys_on_row(ui, row, project, works, shown);

        let room = ui.available_width();
        let narrow = room < STACKS_UNDER;
        // A tick is small enough to stay beside its name.
        let is_tick = row.is_tick();
        let stacked = narrow && !is_tick;
        let names = if narrow && is_tick {
            room - GUTTER - 40.0
        } else if stacked {
            room - GUTTER
        } else {
            (room * 0.5).min(340.0)
        };
        let weak = theme::TEXT_WEAK;
        let (strong, weak) = if works {
            (theme::TEXT, weak)
        } else {
            (dim(theme::TEXT), dim(weak))
        };
        let accent = theme::accent(ui.ctx()).colors();
        let lay = |text: &str, font: FontId, color: Color32| {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = names - 14.0;
            let plain = egui::TextFormat::simple(font, color);
            let mut at = 0;
            for mark in shown.query.marks(text) {
                job.append(&text[at..mark.start], 0.0, plain.clone());
                // Underlined too, not told by its colour alone.
                let found = egui::TextFormat {
                    underline: Stroke::new(1.0, accent.text),
                    background: accent.soft,
                    color: accent.text,
                    ..plain.clone()
                };
                job.append(&text[mark.clone()], 0.0, found);
                at = mark.end;
            }
            job.append(&text[at..], 0.0, plain);
            ui.painter().layout_job(job)
        };
        let name = lay(tr(row.name()), FontId::proportional(13.0), strong);
        // (Where a look of one's own is in use, nobody has to be told how to
        // get to it.)
        let under = says && !row.says().is_empty() && !(row.is_made() && works);
        let under = under.then(|| lay(tr(row.says()), dialog::help_font(), weak));
        let text_height = name.size().y + under.as_ref().map_or(0.0, |u| u.size().y + 1.0);
        let control_height = 30.0;
        let height = if stacked {
            text_height + control_height + 10.0
        } else {
            (text_height + 10.0).max(control_height + 4.0)
        };
        let (rect, back) = ui.allocate_exact_size(vec2(room, height), Sense::CLICK);

        let in_hand = self.watched(ui.input(|i| i.time)) == Some(id);
        let mut inner = child(ui, rect, Layout::top_down(Align::Min));
        let ui = &mut inner;
        if in_hand {
            // It alone stays as clear as ever while the view is watched.
            ui.set_opacity(1.0);
            ui.painter().rect_filled(rect, 6.0, theme::PANEL);
        }
        if let Some((lit, since)) = &mut self.lit
            && *lit == id
        {
            let now = ui.input(|i| i.time);
            let since = *since.get_or_insert(now);
            let left = 1.0 - ((now - since) / LIT_FOR).clamp(0.0, 1.0) as f32;
            ui.painter()
                .rect_filled(rect, 5.0, accent.soft.gamma_multiply(left.sqrt()));
            if left > 0.0 {
                ui.request_repaint();
            } else {
                self.lit = None;
            }
        }
        let top = if stacked {
            rect.top() + 5.0
        } else {
            rect.center().y - text_height / 2.0
        };
        let at = pos2(rect.left() + GUTTER, top);
        let name_height = name.size().y;
        ui.painter().galley(at, name, strong);
        if let Some(under) = under {
            let at = at + vec2(0.0, name_height + 1.0);
            ui.painter().galley(at, under, weak);
        }
        let dot = pos2(rect.left() + 11.0, top + name_height / 2.0);
        if changed {
            let area = Rect::from_center_size(dot, Vec2::splat(TARGET));
            let response = ui.interact(area, ui.id().with((id, "dot")), Sense::CLICK);
            response.widget_info(|| {
                let name = crate::trf!("{}: changed. Back to standard", tr(row.name()));
                WidgetInfo::labeled(WidgetType::Button, true, name)
            });
            let size = if response.hovered() { 4.8 } else { 3.6 };
            ui.painter().circle_filled(dot, size, accent.light);
            if response.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let tip = crate::trf!("Changed by you. Click to go back to {}.", row.standard());
            if response.on_hover_text(tip).clicked() {
                shown.settings.put_back(id);
            }
        } else if project {
            let square = Rect::from_center_size(dot, vec2(5.0, 5.0));
            ui.painter().rect_filled(square, 1.0, theme::OUTLINE);
        }

        // The control, in a column of its own.
        let control = if stacked {
            Rect::from_min_max(
                pos2(rect.left() + GUTTER, rect.bottom() - control_height - 4.0),
                rect.max,
            )
        } else {
            Rect::from_min_max(pos2(rect.left() + GUTTER + names, rect.top()), rect.max)
        };
        let mut inner = child(ui, control, Layout::left_to_right(Align::Center));
        if !works {
            inner.disable();
        }
        let store = if project {
            &mut *shown.project
        } else {
            &mut *shown.settings
        };
        let response = row.control(&mut inner, store);
        // The name does what a click on its tick does.
        if is_tick && works && back.clicked() {
            let on = row.value(store) == tr("On");
            row.step(store, if on { -1 } else { 1 });
        }
        let both = back.union(response.clone());
        both.right_click_menu_too(response.id, |ui| {
            if !project
                && ui
                    .add_when(
                        changed,
                        tr("It is standard already"),
                        egui::Button::new(tr(BACK)),
                    )
                    .clicked()
            {
                shown.settings.put_back(id);
                ui.close();
            }
            if ui.button(tr("Copy its name")).clicked() {
                ui.ctx().copy_text(tr(row.name()).to_string());
                ui.close();
            }
        });
        // What the eye has beside the control, for who hears it.
        let mut heard = Vec::new();
        if changed {
            heard.push(tr("Changed").to_string());
        }
        heard.push(if project {
            crate::trf!("In a new project: {}", row.standard())
        } else {
            crate::trf!("Standard: {}", row.standard())
        });
        let more = [row.says(), row.tip()]
            .into_iter()
            .filter(|t| !t.is_empty());
        heard.extend(more.map(|t| tr(t).trim_end_matches('.').to_string()));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(heard.join(". ")));
        let mut tip = tr(row.tip()).to_string();
        if !tip.is_empty() {
            tip.push_str("\n\n");
        }
        if project {
            tip.push_str(&crate::trf!("In a new project: {}", row.standard()));
        } else {
            tip.push_str(&crate::trf!("Standard: {}", row.standard()));
        }
        back.on_hover_text(tip);

        // The keyboard.
        shown.stops.push((id, response.id));
        let first = shown.stops.len() == 1;
        if works
            && (self.goto == Some(Goto::Row(id)) || (first && self.goto == Some(Goto::FirstRow)))
        {
            self.goto = None;
            response.request_focus();
            ui.scroll_to_rect(rect.expand2(vec2(0.0, 40.0)), None);
        } else if response.gained_focus() && self.by_keyboard {
            ui.scroll_to_rect(rect.expand2(vec2(0.0, 24.0)), None);
        }
        if response.has_focus() {
            hold_arrows(ui, response.id);
            dialog::keyboard_frame(ui, rect);
        }
        self.note_change(ui.ctx(), row, page, before, shown);
    }

    /// The keys on the row the keyboard is on: `Left` and `Right` change it
    /// (with `Shift` ten steps), `Up` and `Down` go to the next,
    /// `Backspace` puts it back.
    pub(super) fn keys_on_row(
        &mut self,
        ui: &Ui,
        row: &'static dyn Row,
        project: bool,
        works: bool,
        shown: &mut Shown<'_>,
    ) {
        let id = row.id();
        let Some(at) = self.stops.iter().position(|(stop, _)| *stop == id) else {
            return;
        };
        if !ui.memory(|m| m.has_focus(self.stops[at].1)) || Popup::is_any_open(ui.ctx()) {
            return;
        }
        let by = arrows(ui, Key::ArrowLeft, Key::ArrowRight);
        if by != 0 && works {
            let store = if project {
                &mut *shown.project
            } else {
                &mut *shown.settings
            };
            row.step(store, by);
        }
        let to = arrows(ui, Key::ArrowUp, Key::ArrowDown).signum();
        if to != 0 {
            let next = at as i32 + to;
            if next < 0 {
                self.goto = Some(Goto::Field);
            } else if let Some((next, _)) = self.stops.get(next as usize) {
                self.goto = Some(Goto::Row(next));
            }
        }
        if !project && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace)) {
            shown.settings.put_back(id);
        }
    }
}
