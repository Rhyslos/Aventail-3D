//! The menu bar along the top of the window (File, Edit, Create, Modes,
//! Select, Tools, Window, Scripts, Help; the Mesh and UV menus have files of their
//! own) and the status bar along the bottom.

use super::layouts::layout_switch;
use super::{MIDDLE_MENUS, Workbench, WorkbenchAction, showing};
use crate::announcing::News;
use crate::commands::CommandId;
use crate::components;
use crate::focus::WhyNot;
use crate::objects::{self, DocRequest};
use crate::palette::Mode;
use crate::panel::Panel;
use crate::project::{
    NEW_SHORTCUT, OPEN_SHORTCUT, Pending, SAVE_AS_SHORTCUT, SAVE_SHORTCUT, recent_label,
};
use crate::settings::SETTINGS_SHORTCUT;
use crate::shape_picker::Shape;
use crate::text::tr;
use crate::theme;
use egui::{KeyboardShortcut, Ui};
use scene::{Command, ObjectKind, PrimitiveKind};

impl Workbench {
    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let work = News {
            words: &self.work_in_words(),
            at_once: false,
            again: false,
        };
        crate::announcing::tell_unseen(ui, "work", work);
        if self.scripts.is_running() {
            // A running script's Stop and progress on the right (decision
            // 0301), the usual texts in the rest.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.script_status(ui);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.status_texts(ui);
                });
            });
        } else {
            // Long work's the same (decision 0330).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.long_work_status(ui) {
                    ui.add_space(12.0);
                }
                self.file_work_status(ui);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.status_texts(ui);
                });
            });
        }
    }

    /// The status bar's two texts: the mode and selection, and the note.
    fn status_texts(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            let selected = match self.document.selection().len() {
                0 => String::new(),
                1 => tr(" 1 object selected.").into(),
                n => crate::trf!(" {} {object|objects} selected.", n),
            };
            let under = match (components::kind_for(self.mode), self.components.hovered()) {
                (Some(_), Some(element)) => crate::trf!(
                    " Under the mouse: {}.",
                    components::describe(&self.document, element)
                ),
                (Some(_), None) if !self.editing_anything() => crate::trf!(
                    " Select an object to see its {}.",
                    self.mode.name().to_lowercase()
                ),
                _ => String::new(),
            };
            let elements = self.selected_elements_text();
            let hidden = self.hidden_text();
            let left = crate::trf!(
                "{} mode: {}.{}{}{}{}",
                self.mode.name(),
                lower_first(self.mode.description()),
                selected,
                elements,
                hidden,
                under
            );
            self.let_go_of_a_hint();
            // That long work has ended stands until it is seen.
            let ended = self.ended_work_stands(ui.ctx());
            let current = match ended {
                true => self.finished.words.as_deref(),
                false => self.note.as_deref(),
            };
            let note = match current {
                Some(note) => note.to_string(),
                None => navigation_hint(self.viewport.options().navigation.scheme),
            };
            // For a screen reader, without what the mouse rests on: that
            // changes all the time.
            let short = crate::trf!(
                "{} mode.{}{}{}",
                self.mode.name(),
                selected,
                elements,
                hidden
            );
            let scene = {
                use std::hash::{Hash, Hasher};
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                (self.document.revision(), &short, self.tool.name()).hash(&mut hash);
                hash.finish()
            };
            let (used, now) = (crate::focus::used(ui.ctx()), ui.input(|i| i.time));
            let (again, answer) = self.note_seen.look(current, scene, used, now);
            let mistake = !ended && self.note.is_some() && self.mistake == self.note;
            // (What the bar at the top says is told there, once.)
            let said = match self.news.says(current) {
                true => String::new(),
                false => current.unwrap_or_default().to_string(),
            };
            if let Some(note) = current {
                self.reporting.note(note);
            }
            let news = News {
                words: &said,
                at_once: answer || mistake,
                again,
            };
            let about = crate::trf!("{}.{}", self.mode.description(), under);
            let reader = (short.trim_end(), about.as_str(), news);
            let back = self.last_deleted.as_ref().map(|d| d.button());
            let busy = self.file_work().is_some();
            if super::status_line::two_sides(ui, left, note, reader, busy, back.as_deref()) {
                self.bring_back();
            }
        });
    }

    /// How the tool in hand is used stands in the corner until the mode or
    /// the layout is another: there it was no longer true (F-719). Answers
    /// and what went wrong stay.
    fn let_go_of_a_hint(&mut self) {
        if self.tool_hint.is_none() {
            return;
        }
        // (A tool taken this frame may have changed the mode itself.)
        let place = (self.mode, self.layout_choice);
        if *self.hint_place.get_or_insert(place) == place {
            return;
        }
        let hint = self.tool_hint.take();
        if self.note == hint {
            self.note = None;
        }
    }

    /// Window → Edit layers: shows the panel, or puts it away.
    pub(super) fn toggle_edit_layers(&mut self) {
        match self.dock.find_tab(&Panel::EditLayers) {
            Some(path) => {
                self.dock.remove_tab(path);
            }
            None => crate::layout::show_tab(&mut self.dock, Panel::EditLayers),
        }
    }

    /// Window → Levels: shows the panel, or puts it away.
    pub(super) fn toggle_levels(&mut self) {
        match self.dock.find_tab(&Panel::Levels) {
            Some(path) => {
                self.dock.remove_tab(path);
            }
            None => crate::layout::show_levels(&mut self.dock),
        }
    }

    /// File → Open recent's projects.
    pub(super) fn recent_entries(&mut self, ui: &mut Ui, actions: &mut Vec<WorkbenchAction>) {
        for path in self.file.recent.clone() {
            if ui
                .button(recent_label(&path))
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                self.ask_then(Pending::Open(Some(path)), actions);
                ui.close();
            }
        }
        ui.separator();
        if ui.button(tr("Clear the list")).clicked() {
            self.file.recent.clear();
            ui.close();
        }
    }

    /// The menus and the Keys button, and the tabs and layouts on their
    /// right if there is room `beside` them.
    pub(super) fn menu_bar(
        &mut self,
        ui: &mut Ui,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
        beside: bool,
    ) {
        crate::dialog::menu(ui, tr("File"), |ui| {
            let entry = |ui: &mut Ui, label: &str, keys: &KeyboardShortcut, help: &str| {
                let keys = ui.ctx().format_shortcut(keys);
                ui.add(egui::Button::new(label).shortcut_text(keys))
                    .on_hover_text(help)
                    .clicked()
            };
            if entry(
                ui,
                tr("New"),
                &NEW_SHORTCUT,
                tr("Start a new, empty project"),
            ) {
                self.ask_then(Pending::New, actions);
                ui.close();
            }
            if entry(ui, tr("Open…"), &OPEN_SHORTCUT, tr("Open a saved project")) {
                self.ask_then(Pending::Open(None), actions);
                ui.close();
            }
            ui.add_enabled_ui(!self.file.recent.is_empty(), |ui| {
                crate::dialog::menu(ui, tr("Open recent"), |ui| {
                    self.recent_entries(ui, actions);
                })
            })
            .response
            .greyed_because(tr("Projects you save or open are listed here"));
            ui.separator();
            if entry(ui, tr("Save"), &SAVE_SHORTCUT, tr("Save the project")) {
                actions.push(WorkbenchAction::Save {
                    path: self.file.path.clone(),
                });
                ui.close();
            }
            if entry(
                ui,
                tr("Save As…"),
                &SAVE_AS_SHORTCUT,
                tr("Save the project under a new name or in another folder"),
            ) {
                actions.push(WorkbenchAction::Save { path: None });
                ui.close();
            }
            ui.separator();
            self.export_entries(ui, actions);
            ui.separator();
            // No key for Quit, on purpose: Ctrl and Q are both used all the
            // time, and a slip shouldn't close the app.
            if ui
                .button(tr("Quit"))
                .on_hover_text(tr("Close the app"))
                .clicked()
            {
                self.ask_then(Pending::Quit, actions);
                ui.close();
            }
        });
        crate::dialog::menu(ui, tr("Edit"), |ui| {
            objects::undo_entries(ui, &self.document, requests);
            ui.separator();
            objects::rename_delete_entries(ui, &mut self.document, &mut self.objects, requests);
            ui.separator();
            self.copy_entries(ui, requests);
            ui.separator();
            let keys = ui.ctx().format_shortcut(&SETTINGS_SHORTCUT);
            if ui
                .add(egui::Button::new(tr("Settings…")).shortcut_text(keys))
                .on_hover_text(tr(
                    "Every preference in one place: look, units, navigation, undo",
                ))
                .clicked()
            {
                self.settings.open();
                ui.close();
            }
        });
        // Menu order as in DESIGN.md: File, Edit, Create, Modes, Select,
        // Tools, Mesh, UV, View, Window, Scripts, Help.
        crate::dialog::menu(ui, tr("Create"), |ui| {
            for shape in Shape::all() {
                // The basic shapes (B), then the rest (Alt + B), the curves
                // last (decision 0138).
                if matches!(
                    shape,
                    Shape::Primitive(PrimitiveKind::Icosphere) | Shape::DrawCurve
                ) {
                    ui.separator();
                }
                if ui
                    .button(shape.name())
                    .on_hover_text(shape.description())
                    .clicked()
                {
                    self.create_shape(shape, requests);
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .button(tr("Group"))
                .on_hover_text(tr("An empty object to hold and organise other objects"))
                .clicked()
            {
                requests.push(DocRequest::Run(Command::Create(ObjectKind::Group)));
                ui.close();
            }
            // The kit helpers in a list of their own, so the Create menu
            // stays short (decision 0160). It stays open while its
            // settings are changed.
            egui::containers::menu::SubMenuButton::new(tr(crate::kit::KIT_MENU))
                .config(
                    crate::dialog::menu_config()
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, |ui| {
                    ui.set_min_width(crate::dialog::MENU_WIDTH);
                    self.kit_menu(ui, requests);
                });
            ui.separator();
            ui.label(
                egui::RichText::new(tr(
                    "Tip: B for the basic shapes, Alt + B for the rest and the curves",
                ))
                .small()
                .color(theme::TEXT_WEAK),
            );
        });
        crate::dialog::menu(ui, tr("Modes"), |ui| {
            for mode in Mode::SHOWN {
                let current =
                    self.mode == mode || (mode == Mode::Model && self.mode == Mode::Object);
                let mut entry = egui::Button::selectable(current, mode.name());
                if let Some(key) = mode.key() {
                    entry = entry.shortcut_text(key.name());
                }
                if ui.add(entry).on_hover_text(mode.description()).clicked() {
                    self.mode = mode;
                    ui.close();
                }
            }
        });
        for title in MIDDLE_MENUS {
            crate::dialog::menu(ui, tr(title), |ui| {
                if title == "Select" {
                    self.select_menu(ui);
                }
                if title == "Tools" {
                    self.tools_menu(ui);
                }
                if title == "UV" {
                    self.uv_menu_entries(ui, requests);
                }
                if title == "Mesh" {
                    self.mesh_menu(ui, requests);
                }
            });
        }
        crate::dialog::menu(ui, tr("View"), |ui| {
            if ui
                .button(tr("Reset view"))
                .on_hover_text(tr("Go back to the opening camera view"))
                .clicked()
            {
                self.viewport.reset_view();
                ui.close();
            }
            crate::viewport::chrome::frame_entries(ui, &mut self.viewport);
            ui.separator();
            crate::dialog::menu(ui, tr(SHOW_HIDE_MENU), |ui| {
                let entry = |ui: &mut Ui, label: &str, keys: &KeyboardShortcut, help: &str| {
                    let keys = ui.ctx().format_shortcut(keys);
                    ui.add(egui::Button::new(label).shortcut_text(keys))
                        .on_hover_text(help)
                        .clicked()
                };
                if entry(
                    ui,
                    tr("Hide the selection"),
                    &showing::HIDE_KEYS,
                    tr("Hide the selected objects (or the selected polygons while editing)"),
                ) {
                    self.hide(showing::Hiding::Selection);
                    ui.close();
                }
                if entry(
                    ui,
                    tr("Isolate the selection"),
                    &showing::ISOLATE_KEYS,
                    tr("Hide everything except the selection"),
                ) {
                    self.hide(showing::Hiding::Others);
                    ui.close();
                }
                if entry(
                    ui,
                    tr("Show everything"),
                    &showing::SHOW_ALL_KEYS,
                    tr("Show all that's hidden"),
                ) {
                    self.show_everything();
                    ui.close();
                }
            });
            ui.separator();
            crate::viewport::chrome::grid_entries(ui, &mut self.viewport.options_mut().grid_detail);
            ui.separator();
            if ui.button(tr("Reset panel layout")).clicked() {
                self.reset_layout();
                ui.close();
            }
        });
        crate::dialog::menu(ui, tr("Window"), |ui| {
            let shown = self.dock.find_tab(&Panel::UvEditor).is_some();
            if ui
                .add(egui::Button::selectable(shown, tr(UV_EDITOR_ENTRY)))
                .on_hover_text(tr(
                    "Show the UV Editor beside the viewport, or put it away. The UV Edit layout \
                     (top right) always has it.",
                ))
                .clicked()
            {
                self.toggle_uv_editor();
                ui.close();
            }
            let layers_shown = self.dock.find_tab(&Panel::EditLayers).is_some();
            if ui
                .add(egui::Button::selectable(
                    layers_shown,
                    tr(EDIT_LAYERS_ENTRY),
                ))
                .on_hover_text(tr(
                    "Show the Edit layers panel beside Objects, or put it away. It shows by \
                     itself once an object has more than one layer.",
                ))
                .clicked()
            {
                self.toggle_edit_layers();
                ui.close();
            }
            let levels_shown = self.dock.find_tab(&Panel::Levels).is_some();
            if ui
                .add(egui::Button::selectable(levels_shown, tr(LEVELS_ENTRY)))
                .on_hover_text(tr(
                    "Show the Levels panel beside Attributes, or put it away: the selected shape's levels of detail and how each is made. It shows by itself when a shape with levels is selected.",
                ))
                .clicked()
            {
                self.toggle_levels();
                ui.close();
            }
            self.scripts_panel_entry(ui, tr(SCRIPTS_ENTRY));
        });
        crate::dialog::menu(ui, tr("Scripts"), |ui| self.scripts_menu(ui, actions));
        // The Sculpt menu, in Sculpt mode only (decision 0310): the
        // last before Help, so that the others keep their places (0370).
        if self.mode == Mode::Sculpt {
            crate::dialog::menu(ui, tr("Sculpt"), |ui| self.sculpt_menu(ui));
        }
        crate::dialog::menu(ui, tr("Help"), |ui| {
            if ui
                .button(tr(MANUAL_ENTRY))
                .on_hover_text(tr("Open the user manual in your web browser"))
                .clicked()
            {
                self.open_manual(ui.ctx());
                ui.close();
            }
            if ui
                .button(tr(GLOSSARY_ENTRY))
                .on_hover_text(tr(
                    "What the app's words mean: points, pieces, seams, pivots, smoothing and the \
                     rest, each explained in plain words, in your web browser",
                ))
                .clicked()
            {
                self.open_glossary(ui.ctx());
                ui.close();
            }
            if ui
                .add(
                    egui::Button::new(tr(SEARCH_ENTRY))
                        .shortcut_text(crate::command_search::SEARCH_KEY.name()),
                )
                .on_hover_text(tr("Find any command by typing part of its name"))
                .clicked()
            {
                self.search.open();
                ui.close();
            }
            if ui
                .button(tr("Keys"))
                .on_hover_text(tr(
                    "Every key on a drawn keyboard (also the Keys button on the menu bar)",
                ))
                .clicked()
            {
                self.shortcuts.open = true;
                ui.close();
            }
            if ui
                .button(tr(super::reporting::REPORT_ENTRY))
                .on_hover_text(tr(super::reporting::REPORT_HELP))
                .clicked()
            {
                self.start_report();
                ui.close();
            }
            ui.separator();
            crate::dialog::menu(ui, tr(DEVELOPER_MENU), |ui| {
                if ui
                    .button(tr("Add a heavy test shape"))
                    .on_hover_text(tr(
                        "Adds a bumpy ball of 3 million polygons, like a detailed model you \
                         might import, to see how your computer copes with heavy shapes. Undo \
                         takes it away again.",
                    ))
                    .clicked()
                {
                    self.add_heavy_test_shape();
                    ui.close();
                }
            });
            ui.separator();
            if ui.button(crate::trf!("About {}", self.info.name)).clicked() {
                self.about_open = true;
                ui.close();
            }
        });
        self.keys_button(ui);
        if beside {
            self.tabs_and_layouts(ui);
        }
    }

    /// Whether the menu bar has too little room for the tabs and layouts
    /// beside its menus, in a small window or with a large interface: they
    /// then have a row of their own, rather than lying over the last menus
    /// (decisions 0362 and 0368). Menus that don't fit the line even so are
    /// behind its » button.
    pub(super) fn narrow(&self, ui: &Ui) -> bool {
        self.menus_width(ui) + self.tabs_and_layouts_width(ui) > ui.available_width()
    }

    /// How wide the menus and the Keys button are, all on one line.
    fn menus_width(&self, ui: &Ui) -> f32 {
        let titles = [tr("File"), tr("Edit"), tr("Create"), tr("Modes")]
            .into_iter()
            .chain(MIDDLE_MENUS.map(tr))
            .chain([tr("View"), tr("Window"), tr("Scripts"), tr("Help")])
            .chain((self.mode == Mode::Sculpt).then(|| tr("Sculpt")))
            .chain([tr(super::shortcuts::KEYS_BUTTON)]);
        // (The space either side of a menu's name is egui's own.)
        titles
            .map(|title| {
                text_width(ui, title, egui::TextStyle::Button) + 4.0 + ui.spacing().item_spacing.x
            })
            .sum()
    }

    /// The least room the tabs (or the project's name) and the layouts take
    /// on the right of the menu bar.
    fn tabs_and_layouts_width(&self, ui: &Ui) -> f32 {
        use crate::viewport::{LayoutSwitch, TabPlacement};
        let tabs = match &self.tab_strip {
            Some(strip) if strip.placement == TabPlacement::InMenuBar => super::layouts::TABS_ROOM,
            Some(_) => 0.0,
            None => {
                let badge = match self.has_unsaved_changes() {
                    true => 12.0 + 6.0 + text_width(ui, tr("Unsaved"), egui::TextStyle::Small),
                    false => 0.0,
                };
                let name = self.file.name();
                (badge + text_width(ui, &name, egui::TextStyle::Body))
                    .max(super::layouts::TABS_ROOM)
            }
        };
        let layouts = match self.viewport.options().layout_switch {
            LayoutSwitch::Buttons => super::layout_buttons::LEAST_WIDTH,
            LayoutSwitch::SmallTabs => super::layouts::layouts()
                .iter()
                .map(|(name, ..)| text_width(ui, name, egui::TextStyle::Body) + 16.0)
                .sum(),
        };
        // The gaps `layout_switch` leaves between them.
        tabs + layouts + 34.0
    }

    /// Whether the window is so low, in points, that the menus stand behind
    /// one button beside the tabs rather than on a line of their own, which
    /// the view needs more (decision 0370).
    pub(super) fn low(&self, ui: &Ui) -> bool {
        ui.ctx().content_rect().height() < LOW_WINDOW
    }

    /// The tabs and the layouts on a row above the menu bar, when it is
    /// too narrow for them; in a `low` window the menus stand there too,
    /// behind one button.
    pub(super) fn narrow_row(
        &mut self,
        ui: &mut Ui,
        low: bool,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
    ) {
        if let Some(strip) = self.tab_strip.as_mut() {
            // Beside the layouts, wherever Settings has them.
            strip.placement = crate::viewport::TabPlacement::InMenuBar;
        }
        egui::Panel::top("tabs and layouts")
            .frame(theme::menu_bar_frame())
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = super::layout_buttons::BAR_HEIGHT;
                ui.horizontal(|ui| {
                    if low {
                        let side = super::layout_buttons::BAR_HEIGHT;
                        let name = tr("Menu bar");
                        crate::focus::in_part(ui, crate::focus::Part::Menus, name, |ui| {
                            let place = ui
                                .allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
                            crate::overflow::more_at(
                                ui,
                                place,
                                tr(MENUS_BUTTON),
                                |painter, rect| {
                                    let icon = crate::icons::Icon::Menu;
                                    let at = rect.shrink(6.0);
                                    crate::icons::paint(painter, at, icon, theme::TEXT);
                                },
                                |ui| self.menu_bar(ui, actions, requests, false),
                            );
                        });
                    }
                    self.tabs_and_layouts(ui);
                });
            });
    }

    /// The open projects' tabs, and the layouts on their right.
    fn tabs_and_layouts(&mut self, ui: &mut Ui) {
        let unsaved = self.has_unsaved_changes();
        let style = self.viewport.options().layout_switch;
        let name = self.file.name();
        let tabs = self.tab_strip.as_mut();
        let current = self.layout_choice;
        let part = crate::focus::Part::Projects;
        let choice = crate::focus::in_part(ui, part, tr(super::PROJECTS_PART), |ui| {
            layout_switch(ui, &name, unsaved, current, style, tabs)
        });
        if let Some(choice) = choice {
            self.switch_layout(choice);
        }
    }
}

/// `text` with its first letter small, for the middle of a sentence
/// (names such as UV keep their capitals).
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// How wide `text` is on one line.
fn text_width(ui: &Ui, text: &str, style: egui::TextStyle) -> f32 {
    let font = style.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, theme::TEXT);
    galley.size().x
}

/// Under this height, in points, the menus are behind one button: 200% in
/// the smallest window.
const LOW_WINDOW: f32 = 330.0;

/// The button that holds all menus in a very low window.
pub(crate) const MENUS_BUTTON: &str = crate::text!("Menus");

/// Help → User manual.
pub(crate) const MANUAL_ENTRY: &str = crate::text!("User manual");

/// Help → Words used in the app: the manual's glossary (decision 0126).
pub(crate) const GLOSSARY_ENTRY: &str = crate::text!("Words used in the app");

/// Help → Search for a command.
pub(crate) const SEARCH_ENTRY: &str = crate::text!("Search for a command");

/// Help → Developer: tools for checking the app itself (decision 0126).
pub(crate) const DEVELOPER_MENU: &str = crate::text!("Developer");

/// View → Show and hide (decision 0126).
pub(crate) const SHOW_HIDE_MENU: &str = crate::text!("Show and hide");

/// The Window menu's entry for the Edit layers panel.
pub(crate) const EDIT_LAYERS_ENTRY: &str = crate::text!("Edit layers");

/// The Window menu's entry for the Levels panel (decision 0165).
pub(crate) const LEVELS_ENTRY: &str = crate::text!("Levels");

/// The Window menu's entry for the Scripts panel (decision 0303).
pub(crate) const SCRIPTS_ENTRY: &str = crate::text!("Scripts");

/// The Window menu's entry for the UV Editor.
pub(crate) const UV_EDITOR_ENTRY: &str = crate::text!("UV Editor");

/// The status bar's standing hint: the navigation controls in use.
pub fn navigation_hint(scheme: tools::Scheme) -> String {
    format!("{}: {}", scheme.name(), scheme.summary())
}

/// Menu entries for commands from the command list, each with its key;
/// one not built yet is greyed out, saying when it arrives. Returns the
/// command clicked, if any.
pub(super) fn commands_entries(ui: &mut Ui, list: &[CommandId]) -> Option<CommandId> {
    let mut chosen = None;
    for command in list {
        let info = command.info();
        let mut button = egui::Button::new(info.name);
        if let Some(keys) = info.shortcut {
            button = button.shortcut_text(ui.ctx().format_shortcut(&keys));
        }
        let built = info.arrives.is_none();
        let response = ui.add_enabled(built, button);
        match info.arrives {
            Some(when) => {
                response.greyed_because(format!("{}\n{when}", info.help));
            }
            None => {
                if response.on_hover_text(info.help).clicked() {
                    chosen = Some(*command);
                }
            }
        }
    }
    chosen
}
