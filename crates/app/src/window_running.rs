//! The running app's frame: the tabs' window drawn, what the person asked
//! for carried out (each action for the tab it came from, decision
//! 0266), background work reported back, and the settings saved.

use super::{
    App, BRUSHES_KEY, LAYOUT_KEY, LIBRARY_GRAPHS_KEY, MATERIAL_LAYOUT_KEY, OWN_BOXES_KEY,
    PAINT_LAYOUT_KEY, RECENT_KEY, RECIPES_KEY, SCULPT_LAYOUT_KEY, USED_COLOURS_KEY, UV_LAYOUT_KEY,
    Values,
};
use crate::file_work::AfterWork;
use crate::project;
use crate::reading::Reading;
use crate::updates::{self, PendingInstall};
use eframe::egui;
use std::time::{Duration, Instant};
use ui::{TabId, Workbench, WorkbenchAction};

impl App {
    /// One frame of the running app.
    pub(super) fn frame(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(debug_assertions)]
        super::lost::lose_the_card_when_told(frame, false);
        // On a lost card nothing drawn shows: this window closes, and
        // another opens with everything as it is.
        if self.card_lost() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        crate::platform::keep_keyboard_focus(frame);
        super::keep_smallest_size(&ctx);
        // Tabs opened or closed since last frame get or lose their parts.
        self.parts.follow(&mut self.tabs);
        // The window's close button: wait for a save or export under way,
        // and ask about unsaved changes (in every tab) first.
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            if self.files.busy() {
                let workbench = self.tabs.get_or_active_mut(self.files_tab);
                self.files.close_when_done(workbench, false);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if !self.tabs.request_close() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        let pen = self.tablet.poll(frame);
        let workbench = self.tabs.active_mut();
        workbench.set_tablet_readings(pen.readings, pen.now);
        // Only while the eyedropper is held and dragged (decision 0359).
        workbench.set_reads_screens(crate::platform::READS_SCREENS);
        if workbench.wants_screen_colour() {
            workbench.set_screen_colour(crate::platform::colour_under_the_mouse());
        }
        let active = self.tabs.active_id();
        let actions = match self.parts.get_mut(active) {
            Some(parts) => self.tabs.show(ui, parts.renderer.as_mut()),
            None => Vec::new(),
        };
        // What the app did (opened, restored, ...) shows on the next frame.
        if !actions.is_empty() {
            ctx.request_repaint();
        }
        for (tab, action) in actions {
            self.carry_out(tab, action, &ctx);
        }
        // A tab opened by what was carried out gets its parts now, so its
        // first frame has its renderer.
        self.parts.follow(&mut self.tabs);
        self.sleep_tabs(&ctx);
        self.background_work(&ctx);
        self.remember_recent();
        self.say_what_was_refused();
        if self.card_lost() {
            ctx.request_repaint();
        }
        let title = self.tabs.title();
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        #[cfg(debug_assertions)]
        super::lost::lose_the_card_when_told(frame, true);
    }

    /// Carries out `action`, asked for in the tab `tab`.
    fn carry_out(&mut self, tab: TabId, action: WorkbenchAction, ctx: &egui::Context) {
        if let WorkbenchAction::OpenInNewTab { path } = action {
            project::open_in(&mut self.tabs, &mut self.readings, tab, path, true);
            return;
        }
        // What a crash left goes into a tab with nothing to lose.
        match action {
            WorkbenchAction::Restore {
                folder,
                copy,
                project,
            } => {
                self.parts
                    .restore(&mut self.tabs, tab, &folder, &copy, project);
                return;
            }
            WorkbenchAction::OpenAsSaved { folder, path } => {
                self.parts.open_as_saved(&mut self.tabs, tab, &folder, path);
                return;
            }
            WorkbenchAction::Open { path } => {
                project::open_in(&mut self.tabs, &mut self.readings, tab, path, false);
                return;
            }
            WorkbenchAction::OpenSaveBefore { path, before, when } => {
                project::open_save_before(&mut self.tabs, tab, path, &before, &when);
                return;
            }
            WorkbenchAction::DiscardBackups { folder } => {
                self.parts.discard_leftover(&mut self.tabs, tab, &folder);
                return;
            }
            _ => {}
        }
        if matches!(
            action,
            WorkbenchAction::Save { .. }
                | WorkbenchAction::Export(_)
                | WorkbenchAction::ExportKit(_)
                | WorkbenchAction::ExportToTarget(_)
        ) && !self.files.busy()
        {
            self.files_tab = Some(tab);
        }
        if matches!(action, WorkbenchAction::Quit) {
            if self.files.busy() {
                let workbench = self.tabs.get_or_active_mut(self.files_tab);
                self.files.close_when_done(workbench, true);
            } else {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let Some(workbench) = self.tabs.get_mut(tab) else {
            return;
        };
        match action {
            // Where it goes is asked at once; the rest may wait for paint
            // and scripts, and comes back with the name.
            WorkbenchAction::Save { path: None } => {
                if let Some(path) = project::where_to_save(workbench, None) {
                    workbench.go_on_with(WorkbenchAction::Save { path: Some(path) });
                    ctx.request_repaint();
                }
            }
            WorkbenchAction::Export(mut request) if request.path.is_none() => {
                if let Some(path) = project::export_path(workbench, &request) {
                    request.path = Some(path);
                    workbench.go_on_with(WorkbenchAction::Export(request));
                    ctx.request_repaint();
                }
            }
            WorkbenchAction::ExportKit(mut request) if request.folder.is_none() => {
                if let Some(folder) = project::kit_folder(workbench, &request) {
                    request.folder = Some(folder);
                    workbench.go_on_with(WorkbenchAction::ExportKit(request));
                    ctx.request_repaint();
                }
            }
            WorkbenchAction::Save { path } => {
                if let Some(path) = project::where_to_save(workbench, path) {
                    if let Err(why) = project::may_save_to(&self.tabs, tab, &path) {
                        if let Some(workbench) = self.tabs.get_mut(tab) {
                            workbench.save_failed(&why);
                        }
                        return;
                    }
                    if let Some(parts) = self.parts.get_mut(tab) {
                        parts.backups.save_begins();
                    }
                    if let Some(workbench) = self.tabs.get_mut(tab) {
                        self.files.save(workbench, path);
                    }
                }
            }
            WorkbenchAction::Autosave { document, keep } => {
                if let Some(parts) = self.parts.get_mut(tab) {
                    parts.backups.write(*document, keep, workbench);
                }
            }
            WorkbenchAction::Export(request) => {
                if let Some(path) = project::export_path(workbench, &request) {
                    self.files.export(workbench, request, path);
                }
            }
            WorkbenchAction::ExportKit(request) => {
                if let Some(folder) = project::kit_folder(workbench, &request) {
                    self.files.export_kit(workbench, request, folder);
                }
            }
            WorkbenchAction::ExportToTarget(request) => {
                self.files.export_to_game(workbench, request);
            }
            WorkbenchAction::OpenSettingsFolder => {
                match eframe::storage_dir(crate::branding::APP_ID) {
                    Some(folder) => {
                        if let Err(why) = crate::platform::open_outside(&folder) {
                            workbench.set_note(words::trf!(
                                "{} couldn't be opened in another program ({}).",
                                folder.display(),
                                why
                            ));
                        }
                    }
                    None => workbench.set_note(
                        words::tr("The app has no folder of its own on this computer.").to_string(),
                    ),
                }
            }
            WorkbenchAction::KeepSettingsCopy => {
                let kept = eframe::storage_dir(crate::branding::APP_ID)
                    .map_or(Ok(()), |folder| crate::settings_file::keep_copy(&folder));
                if let Err(why) = kept {
                    workbench.set_note(words::trf!(
                        "No copy of the settings file could be kept ({}). Undo in the Settings \
                         window brings your settings back while it is open.",
                        why
                    ));
                }
            }
            WorkbenchAction::OpenOutside { path } => {
                if let Err(why) = crate::platform::open_outside(&path) {
                    workbench.set_note(words::trf!(
                        "{} couldn't be opened in another program ({}).",
                        path.display(),
                        why
                    ));
                }
            }
            WorkbenchAction::SkipUpdate => self.updating.skipped(),
            WorkbenchAction::InstallUpdate { now } => {
                if let Some(installer) = self.updating.ready.clone() {
                    updates::set_pending(PendingInstall {
                        installer,
                        reopen: now,
                    });
                    if now {
                        // Closing asks about unsaved changes as usual.
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            WorkbenchAction::Import { path } => {
                if let Some(path) = project::which_to_import(workbench, path) {
                    self.readings
                        .start(&mut self.tabs, tab, Reading::Shapes(path));
                }
            }
            WorkbenchAction::ImportPaintImage { material, path } => {
                if let Some(path) = project::which_paint_image(workbench, &material, path) {
                    self.readings
                        .start(&mut self.tabs, tab, Reading::Picture(path, material));
                }
            }
            other => file_action(workbench, other),
        }
    }

    /// Puts tabs left long enough ago to sleep (decision 0267), or every
    /// tab left at once while memory is low, and looks again when one
    /// will be due (and every little while for memory meanwhile).
    fn sleep_tabs(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let low = self.memory.low(now, crate::platform::memory);
        let parts = &mut self.parts;
        if let Some(wait) = self
            .tabs
            .sleep_tabs(now, low, |id| parts.sleep_renderer(id))
        {
            ctx.request_repaint_after(wait.min(crate::memory::LOOK_EVERY));
        }
    }

    /// Reports background work back: updates, every tab's backups and
    /// emergency snapshot, and the save or export under way.
    fn background_work(&mut self, ctx: &egui::Context) {
        if self.updating.update(self.tabs.active_mut()) {
            // Hand on what the looking finds without waiting for input.
            ctx.request_repaint_after(Duration::from_secs(5));
        }
        // The emergency snapshots are taken between frames, when each
        // document is whole.
        if let Some(wait) = self.parts.update(&mut self.tabs) {
            ctx.request_repaint_after(wait);
        }
        let workbench = self.tabs.get_or_active_mut(self.files_tab);
        match self.files.update(workbench) {
            AfterWork::Stay => {}
            // The close button was pressed meanwhile: try again, so
            // changes made during the save are asked about.
            AfterWork::AskToClose => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            AfterWork::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.readings.update(&mut self.tabs);
        }
        if self.files.busy() || self.readings.busy() {
            // Look again shortly for the work to be done.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// What goes on while the window is put away: saves, exports and other
    /// long work come in, and the taskbar is told when some has ended.
    pub(super) fn work_while_hidden(&mut self, ctx: &egui::Context) {
        self.background_work(ctx);
        self.tabs.work_while_hidden(ctx);
    }

    /// Writes the recent projects at once when they change, so Open recent
    /// keeps a project even if the app is then killed.
    fn remember_recent(&mut self) {
        let recent = self.tabs.active().recent_projects();
        if recent != self.recent_written.as_slice()
            && let Some(settings) = self.settings.as_mut()
        {
            self.recent_written = recent.to_vec();
            if let Some(note) = settings.save_one(RECENT_KEY, &self.recent_written) {
                self.tabs.active_mut().set_note(note);
            }
        }
    }

    /// Saves the settings (shared by every tab) and the panel layouts, as
    /// the tab in use has them, in the app's own file: eframe's, which it
    /// writes in place, keeps only the window's size and place.
    pub(super) fn save(&mut self) {
        let now = settings_of(self.tabs.active());
        if let Some(note) = self.settings.as_mut().and_then(|s| s.save(now)) {
            self.tabs.active_mut().set_note(note);
        }
    }

    /// A normal close: no tab's backup copies are needed any more.
    pub(super) fn on_exit(&mut self) {
        // A save or export under way is finished first.
        let workbench = self.tabs.get_or_active_mut(self.files_tab);
        self.files.finish(workbench);
        self.parts.end();
        // The settings being written are finished too.
        self.settings = None;
    }
}

/// The settings to remember, as `workbench` (the tab in use) has them.
pub(super) fn settings_of(workbench: &Workbench) -> Values {
    let mut out = Values::default();
    let storage = &mut out;
    eframe::set_value(storage, LAYOUT_KEY, workbench.layout());
    eframe::set_value(storage, UV_LAYOUT_KEY, workbench.uv_layout());
    eframe::set_value(storage, PAINT_LAYOUT_KEY, workbench.paint_layout());
    eframe::set_value(storage, MATERIAL_LAYOUT_KEY, workbench.material_layout());
    eframe::set_value(storage, SCULPT_LAYOUT_KEY, workbench.sculpt_layout());
    eframe::set_value(storage, BRUSHES_KEY, &workbench.saved_brushes());
    eframe::set_value(storage, OWN_BOXES_KEY, &workbench.own_library());
    eframe::set_value(storage, LIBRARY_GRAPHS_KEY, &workbench.graph_library());
    eframe::set_value(storage, RECIPES_KEY, &workbench.saved_recipes());
    eframe::set_value(storage, USED_COLOURS_KEY, &workbench.used_colours());
    eframe::set_value(storage, RECENT_KEY, &workbench.recent_projects());
    out.set_settings(&workbench.kept_settings());
    out
}

/// Carries out an action that only asks for a file and reads or writes
/// it, for `workbench`.
fn file_action(workbench: &mut Workbench, action: WorkbenchAction) {
    match action {
        WorkbenchAction::ChooseStencil { path } => project::choose_stencil(workbench, path),
        WorkbenchAction::ChooseReference { path } => project::choose_reference(workbench, path),
        WorkbenchAction::ChoosePhoto { path } => project::choose_photo(workbench, path),
        WorkbenchAction::ChooseStamp { path } => project::choose_stamp(workbench, path),
        WorkbenchAction::ChooseAlpha { path } => project::choose_alpha(workbench, path),
        WorkbenchAction::RunScript { path } => project::run_script(workbench, path),
        WorkbenchAction::InstallScript { path } => project::install_script(workbench, path),
        WorkbenchAction::ExportScript {
            file,
            project: kept,
            path,
        } => project::export_script(workbench, &file, kept, path),
        WorkbenchAction::ChooseScriptFolder { path, start } => {
            project::choose_script_folder(workbench, path, start);
        }
        WorkbenchAction::ChooseUvTexture { path } => project::choose_uv_texture(workbench, path),
        WorkbenchAction::ExportUvLayout { svg, path } => {
            project::export_uv_layout(workbench, svg, path);
        }
        WorkbenchAction::ImportPalette { path } => project::import_palette(workbench, path),
        WorkbenchAction::ExportPalette { index, path } => {
            project::export_palette(workbench, index, path);
        }
        WorkbenchAction::SavePreset { kind, path } => project::save_preset(workbench, kind, path),
        WorkbenchAction::LoadPreset { path } => project::load_preset(workbench, path),
        WorkbenchAction::SaveBoxFile { path } => project::save_box_file(workbench, path),
        WorkbenchAction::LoadBoxFile { path } => project::load_box_file(workbench, path),
        WorkbenchAction::SavePack { path } => project::save_pack(workbench, path),
        WorkbenchAction::BringIntoLibrary { path } => project::bring_into_library(workbench, path),
        WorkbenchAction::ChooseBakeFolder => project::choose_bake_folder(workbench),
        WorkbenchAction::ChooseGraphTexturesFolder => {
            project::choose_graph_textures_folder(workbench);
        }
        WorkbenchAction::ChooseExportFolder { start } => {
            project::choose_export_folder(workbench, start);
        }
        // Carried out by the tabs or the frame itself.
        _ => {}
    }
}
