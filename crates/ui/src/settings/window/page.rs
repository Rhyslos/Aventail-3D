//! What a page shows: its sections, what stands under them, or what a search
//! finds.

use super::*;

impl SettingsWindow {
    /// Whether a search or the Changed switch chooses what is shown.
    pub(super) fn searching(&self, shown: &Shown<'_>) -> bool {
        self.changed_only || !shown.query.is_empty()
    }

    /// The settings a search (or the Changed switch) finds, in the order of
    /// the pages.
    pub(super) fn found(
        &self,
        shown: &Shown<'_>,
    ) -> Vec<(&'static PageOf, &'static SectionOf, &'static dyn Row)> {
        let mut found: Vec<_> = pages::rows()
            .filter(|(_, section, row)| {
                (!self.changed_only || shown.settings.is_changed(row.id()))
                    && shown.query.finds(section, *row)
            })
            .collect();
        if !self.changed_only {
            let project = this_project::PAGE.sections.iter();
            let rows =
                project.flat_map(|s| s.rows.iter().map(move |r| (&this_project::PAGE, s, *r)));
            found.extend(rows.filter(|(_, section, row)| shown.query.finds(section, *row)));
        }
        found
    }

    pub(super) fn page(&mut self, ui: &mut Ui, folded: bool, shown: &mut Shown<'_>) {
        let project = self.page == Page::Project;
        let page = pages::of(self.page).unwrap_or(&this_project::PAGE);
        if !folded {
            ui.horizontal(|ui| {
                ui.set_min_height(26.0);
                ui.add_space(GUTTER);
                let font = theme::semibold(ui.ctx(), 16.0);
                let title = RichText::new(tr(page.name)).font(font);
                let title = ui.label(title.color(theme::TEXT_STRONG));
                crate::focus::heading(&title, 1);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.page_menu(ui, shown);
                });
            });
        }
        if project {
            note(
                ui,
                tr("Saved in the project, not with the app. Each change is a step to undo there."),
            );
        }
        for section in page.sections {
            self.section(ui, page, section, shown);
        }
    }

    /// A heading, its rows, and what is seldom changed under More.
    pub(super) fn section(
        &mut self,
        ui: &mut Ui,
        page: &'static PageOf,
        section: &'static SectionOf,
        shown: &mut Shown<'_>,
    ) {
        if section.hides_when_off && !section.rows.iter().any(|r| r.works(shown.settings)) {
            return;
        }
        // (A row that says why it is off, in a search, needn't here.)
        let says = !section.hides_when_off;
        let key = opened_key(page.page, section);
        let mut opened = shown.settings.get(&interface::SETTINGS_OPENED);
        let rare: Vec<_> = section.rows.iter().filter(|r| r.rare()).collect();
        if let Some(Goto::Row(id)) = self.goto
            && rare.iter().any(|r| r.id() == id)
            && opened.insert(key.clone())
        {
            let opened = opened.clone();
            shown.settings.set(&interface::SETTINGS_OPENED, opened);
        }
        let all_rare = !rare.is_empty() && rare.len() == section.rows.len();
        let is_open = opened.contains(&key);
        let changed = rare.iter().any(|r| shown.settings.is_changed(r.id()));
        ui.add_space(18.0);
        let mut turned = false;
        if all_rare {
            let look = Fold {
                name: tr(section.name),
                count: rare.len(),
                open: is_open,
                heading: true,
                dot: changed && !is_open,
            };
            turned = look.show(ui).clicked();
        } else {
            heading(ui, tr(section.name));
        }
        ui.add_space(4.0);
        for row in section.rows.iter().filter(|r| !r.rare()) {
            self.row(ui, page.page, *row, says, shown);
        }
        if !all_rare && !rare.is_empty() {
            let look = Fold {
                name: if is_open { tr("Less") } else { tr("More") },
                count: rare.len(),
                open: is_open,
                heading: false,
                dot: changed && !is_open,
            };
            turned = look.show(ui).clicked();
        }
        if is_open {
            for row in rare {
                self.row(ui, page.page, *row, says, shown);
            }
        }
        if turned {
            if !opened.remove(&key) {
                opened.insert(key);
            }
            shown.settings.set(&interface::SETTINGS_OPENED, opened);
        }
        if let Some(extra) = section.extra {
            self.extra(ui, extra, shown);
        }
    }

    /// What a search finds, page by page; or the nearest there is.
    pub(super) fn results(&mut self, ui: &mut Ui, shown: &mut Shown<'_>) {
        let mut found = self.found(shown);
        if found.is_empty() {
            if self.changed_only && shown.query.is_empty() {
                heading(ui, tr("Everything is as it comes"));
                note(
                    ui,
                    tr("What you change is listed here, to look over or put back."),
                );
                return;
            }
            heading(ui, tr("Nothing found"));
            if self.changed_only {
                note(
                    ui,
                    tr("Only what you have changed is looked through: Changed is on."),
                );
                return;
            }
            found = nearest(&shown.query, pages::rows());
            note(
                ui,
                if found.is_empty() {
                    tr("Is it a key you look for? They are in the Keys window.")
                } else {
                    tr("Did you mean one of these, or a key?")
                },
            );
            self.button(
                ui,
                tr("Look in Keys…"),
                "",
                |asks, query| {
                    asks.push(Ask::Keys(query));
                },
                shown,
            );
            ui.add_space(12.0);
        }
        let mut last: Option<(Page, &str)> = None;
        for (page, section, row) in found {
            if last != Some((page.page, section.name)) {
                if last.is_some() {
                    ui.add_space(18.0);
                }
                last = Some((page.page, section.name));
                if page.name == section.name {
                    heading(ui, tr(page.name));
                } else {
                    let text = format!("{}  ›  {}", tr(page.name), tr(section.name));
                    heading(ui, &text);
                }
                ui.add_space(4.0);
            }
            self.row(ui, page.page, row, true, shown);
        }
    }

    /// The question before everything goes back.
    pub(super) fn ask_everything(&mut self, ui: &mut Ui, ticks: &mut Ticks, shown: &mut Shown<'_>) {
        let answer = ui
            .horizontal(|ui| {
                ui.add_space(GUTTER);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ticks.show(ui)
                })
                .inner
            })
            .inner;
        self.question = answer.is_none().then_some(*ticks);
        if answer == Some(true) {
            let before = shown.settings.clone();
            let (ids, mut asks) = ticks.put_back(shown.settings);
            shown.asks.append(&mut asks);
            if !ids.is_empty() {
                self.steps.push(Step {
                    ids,
                    project: false,
                    before,
                    said: tr("Everything back to standard").to_string(),
                });
            }
        }
    }

    /// A button under a section's rows.
    pub(super) fn button(
        &mut self,
        ui: &mut Ui,
        name: &str,
        tip: &str,
        does: impl FnOnce(&mut Vec<Ask>, String),
        shown: &mut Shown<'_>,
    ) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(GUTTER);
            let mut response = dialog::plain_button(ui, name);
            if response.gained_focus() {
                ui.scroll_to_rect(response.rect.expand2(vec2(0.0, 24.0)), None);
            }
            if response.has_focus() {
                dialog::keyboard_frame(ui, response.rect);
            }
            if !tip.is_empty() {
                response = response.on_hover_text(tip);
            }
            if response.clicked() {
                does(&mut shown.asks, self.query.clone());
            }
        });
        ui.add_space(6.0);
    }

    /// What a section has besides settings.
    pub(super) fn extra(&mut self, ui: &mut Ui, extra: Extra, shown: &mut Shown<'_>) {
        match extra {
            Extra::Updates => {
                if let Some(status) = shown.around.update {
                    note(ui, status);
                }
                let skipped = &pages::general::SKIPPED_UPDATE;
                if let Some(build) = shown.settings.get(skipped) {
                    note(ui, &crate::trf!("Build {} is skipped.", build));
                    let mut again = false;
                    self.button(
                        ui,
                        tr(crate::settings::ASK_AGAIN),
                        tr("Offer this version again the next time the app starts"),
                        |_, _| again = true,
                        shown,
                    );
                    if again {
                        shown.settings.set(skipped, None);
                    }
                }
            }
            Extra::KeysWindow => self.button(
                ui,
                tr("See every key…"),
                tr("The Keys window: a drawn keyboard, and a search by what a key does"),
                |asks, _| asks.push(Ask::Keys(String::new())),
                shown,
            ),
            Extra::ScriptManager => self.button(
                ui,
                tr("Script manager…"),
                tr(
                    "Scripts' commands, their keys, their places on the command palette and what \
                    they may do",
                ),
                |asks, _| asks.push(Ask::ScriptManager),
                shown,
            ),
            Extra::BackupFolder => match shown.around.backups {
                Some(folder) => {
                    let folder = folder.to_path_buf();
                    note(
                        ui,
                        tr("They are deleted when the app closes normally. They are in:"),
                    );
                    path(ui, &folder);
                    self.button(
                        ui,
                        tr("Open the folder"),
                        tr("Show the backup copies in the computer's file browser"),
                        |asks, _| asks.push(Ask::Folder(folder)),
                        shown,
                    );
                }
                None => note(
                    ui,
                    tr("No folder for backup copies could be found on this computer."),
                ),
            },
            Extra::SettingsFile => {
                note(
                    ui,
                    tr(
                        "Your settings, brushes, own boxes, library graphs and recipes are in one \
                         file, settings.json.",
                    ),
                );
                self.button(
                    ui,
                    tr("Open the settings folder"),
                    tr(
                        "Show it in the computer's file browser: to keep a copy, or take it to \
                        another computer",
                    ),
                    |asks, _| asks.push(Ask::SettingsFolder),
                    shown,
                );
                let mut ask = false;
                self.button(
                    ui,
                    tr(EVERYTHING_BACK),
                    tr("Asks first, and can be undone"),
                    |_, _| ask = true,
                    shown,
                );
                if ask {
                    self.question = Some(Ticks::default());
                }
            }
            Extra::UndoInUse => {
                let (bytes, steps) = shown.around.history;
                let limit = shown.settings.get(&pages::speed::UNDO_MEMORY);
                note(
                    ui,
                    &crate::trf!(
                        "Undo now uses {} of {} ({} {})",
                        crate::undo_memory::format_bytes(bytes),
                        limit.short(),
                        steps,
                        if steps == 1 { tr("step") } else { tr("steps") }
                    ),
                );
            }
            Extra::StartLook => {
                use crate::viewport::{LookChoice, SceneLook};
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_space(GUTTER);
                    ui.label(RichText::new(tr("Start from")).color(theme::TEXT_WEAK));
                    for (choice, look) in [
                        (LookChoice::Standard, SceneLook::STANDARD),
                        (LookChoice::Studio, SceneLook::STUDIO),
                        (LookChoice::Dusk, SceneLook::DUSK),
                        (LookChoice::Classic, SceneLook::CLASSIC),
                    ] {
                        let button = dialog::plain_button(ui, choice.label());
                        button.widget_info(|| {
                            let name = crate::trf!("Start from {}", choice.label());
                            WidgetInfo::labeled(WidgetType::Button, true, name)
                        });
                        if button.has_focus() {
                            dialog::keyboard_frame(ui, button.rect);
                        }
                        let tip = tr("Copy that look's colours and lights here, to change them");
                        if button.on_hover_text(tip).clicked() {
                            let before = shown.settings.clone();
                            pages::viewport::start_from(shown.settings, &look);
                            let own = pages::rows().map(|(_, _, row)| row);
                            self.steps.push(Step {
                                ids: own.filter(|r| r.is_made()).map(|r| r.id()).collect(),
                                project: false,
                                before,
                                said: crate::trf!("Your own look: {}", choice.label()),
                            });
                        }
                    }
                });
            }
            Extra::LastExport => {
                note(
                    ui,
                    tr("The rest is chosen in the Export window, which remembers the last export."),
                );
                self.button(
                    ui,
                    tr("Export…"),
                    "",
                    |asks, _| asks.push(Ask::Export),
                    shown,
                );
            }
        }
    }
}
