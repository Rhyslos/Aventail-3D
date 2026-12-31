//! The workbench's part in command search (decision 0126): what can be
//! found, and carrying out what was chosen.

use super::Workbench;
use super::selection::SelectRequest;
use super::showing::Hiding;
use crate::command_search::{MenuAction, SEARCH_KEY, SearchAction, SearchEntry};
use crate::commands::{ALL, CommandId};
use crate::objects::DocRequest;
use crate::palette::Mode;
use crate::project::Pending;
use crate::text::tr;
use crate::tool_menu::Ready;
use crate::workbench::WorkbenchAction;
use egui::{Modifiers, Ui};

impl Workbench {
    /// Every entry the search can find, with whether it can be used now.
    pub(crate) fn search_entries(&self, ctx: &egui::Context) -> Vec<SearchEntry> {
        let keys = |k: egui::KeyboardShortcut| ctx.format_shortcut(&k);
        let mut out = Vec::new();
        for command in ALL {
            if command.is_group() {
                continue;
            }
            let info = command.info();
            let (place, words) = place_of(command);
            out.push(SearchEntry {
                name: info.name.to_string(),
                place: place.to_string(),
                help: info.help.to_string(),
                words: words.to_string(),
                keys: info.shortcut.map(keys),
                not_now: match self.readiness(command) {
                    Ready::Yes => None,
                    Ready::NotNow(why) => Some(why),
                    Ready::Later(when) => Some(when.to_string()),
                },
                action: SearchAction::Command(command),
            });
        }
        for mode in Mode::SHOWN {
            out.push(SearchEntry {
                name: crate::trf!("{} mode", mode.name()),
                place: tr("Modes").into(),
                help: mode.description().to_string(),
                words: String::new(),
                keys: mode.key().map(|k| k.name().to_string()),
                not_now: None,
                action: SearchAction::Mode(mode),
            });
        }
        for action in MenuAction::ALL {
            let (name, place, help) = action.info();
            out.push(SearchEntry {
                name: name.into(),
                place: place.into(),
                help: help.into(),
                words: action.words().into(),
                keys: action.shortcut().map(keys),
                not_now: self.menu_not_now(action),
                action: SearchAction::Menu(action),
            });
        }
        let running = self.scripts.is_running();
        for (index, command) in self.scripts.commands().into_iter().enumerate() {
            out.push(SearchEntry {
                help: if command.about.is_empty() {
                    tr("A command from one of your scripts").to_string()
                } else {
                    command.about.clone()
                },
                words: String::new(),
                keys: self
                    .scripts
                    .settings
                    .key_of(&command.key)
                    .map(|k| keys(k.shortcut())),
                name: command.name,
                place: tr("Scripts").into(),
                not_now: running.then(|| tr("A script is running: stop it first.").to_string()),
                action: SearchAction::Script(index),
            });
        }
        for shape in crate::shape_picker::Shape::all() {
            out.push(SearchEntry {
                name: shape.name().to_string(),
                place: tr("Create").into(),
                help: shape.description().to_string(),
                words: tr("shape primitive").into(),
                keys: None,
                not_now: None,
                action: SearchAction::Create(shape),
            });
        }
        self.view_entries(&mut out);
        self.paint_entries(&mut out);
        for list in crate::workbench::menu_lists::MenuList::ALL {
            let info = list.info();
            out.push(SearchEntry {
                name: info.name.to_string(),
                place: info.place.to_string(),
                help: info.help.to_string(),
                words: info.words.to_string(),
                keys: None,
                not_now: self.list_not_now(list),
                action: SearchAction::List(list),
            });
        }
        setting_entries(&mut out);
        self.going_entries(ctx, &mut out);
        out
    }

    /// The choices of how things are shown, one entry each: the shading,
    /// what surfaces show, the cameras, the grid lines, the select tools
    /// and the layouts.
    fn view_entries(&self, out: &mut Vec<SearchEntry>) {
        use crate::viewport::{GridDetail, Shading, Surface};
        let mut add = |name: String, place: &str, help: &str, words: &str, action| {
            out.push(SearchEntry {
                name,
                place: place.to_string(),
                help: help.to_string(),
                words: words.to_string(),
                keys: None,
                not_now: None,
                action,
            });
        };
        add(
            crate::trf!("About {}", self.info.name),
            tr("Help"),
            tr("The app's version, licence and where to find it"),
            tr("version licence build"),
            SearchAction::About,
        );
        for shading in Shading::ALL {
            add(
                shading.label().into(),
                tr("Display"),
                shading.explanation(),
                tr("shading look wire solid"),
                SearchAction::Shading(Some(shading)),
            );
        }
        add(
            tr(crate::viewport::look::EDGES_LABEL).into(),
            tr("Display"),
            tr("Draw every edge over the surfaces: on or off"),
            tr("wireframe wires show"),
            SearchAction::Shading(None),
        );
        for surface in Surface::ALL {
            add(
                surface.label().into(),
                tr("Display → Surface"),
                surface.explanation(),
                tr("surface show view uv checker numbered checker per object"),
                SearchAction::Surface(surface),
            );
        }
        for kind in crate::viewport::chrome::MENU_KINDS {
            add(
                kind.name().into(),
                tr("Cameras"),
                crate::viewport::chrome::camera_explanation(kind),
                tr("camera view look"),
                SearchAction::Camera(kind),
            );
        }
        for grid in GridDetail::ALL {
            add(
                grid.label().into(),
                tr("View"),
                tr("How far apart the ground grid's lines are"),
                tr("grid lines"),
                SearchAction::Grid(grid),
            );
        }
        for tool in crate::selecting::SelectTool::ALL {
            add(
                tool.name().into(),
                tr("Select"),
                tool.description(),
                tr("select tool"),
                SearchAction::SelectTool(tool),
            );
        }
        for (name, layout, help) in super::layouts::layouts() {
            if let Ok(layout) = layout {
                add(
                    crate::trf!("{} layout", name),
                    tr("Menu bar"),
                    help,
                    tr("layouts page workspace tab switch"),
                    SearchAction::Layout(layout),
                );
            }
        }
    }

    /// Why a menu's list can't be opened now, if it can't.
    fn list_not_now(&self, list: crate::workbench::menu_lists::MenuList) -> Option<String> {
        use crate::workbench::menu_lists::MenuList;
        let why = match list {
            MenuList::OpenRecent if self.file.recent.is_empty() => {
                tr("Projects you save or open are listed here")
            }
            MenuList::SelectByMaterial if self.selected_materials().is_empty() => {
                tr("Select an object first: its materials are listed here")
            }
            MenuList::ApplyTransforms if self.document.selection().is_empty() => {
                tr("Select the objects to apply first")
            }
            MenuList::ExportScript
                if self.scripts.registry.scripts.is_empty()
                    && self.scripts.project.entries.is_empty() =>
            {
                tr("There is no script to export yet")
            }
            MenuList::ExampleScripts if self.scripts.library.is_none() => {
                tr("There is no folder for your scripts")
            }
            _ => return None,
        };
        Some(why.to_string())
    }

    /// Space opens the search (the project lead's choice), when nothing
    /// is being typed and no window or menu is open.
    pub(super) fn search_keys(&mut self, ui: &Ui, typing: bool) {
        if typing || self.search.open || self.tool_menu.is_open() || self.shape_picker.is_open() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, SEARCH_KEY)) {
            self.search.open();
        }
    }

    /// Draws the search while open and carries out what is chosen.
    pub(super) fn search_window(
        &mut self,
        ctx: &egui::Context,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
    ) {
        if !self.search.open {
            return;
        }
        // The names of the fields in sight, to go to one by its name.
        if !std::mem::replace(&mut self.search.fields_read, true) {
            crate::focus::read_fields(ctx);
        }
        let entries = self.search_entries(ctx);
        if let Some(action) = self.search.show(ctx, &entries) {
            self.run_search(action, ctx, actions, requests);
        }
    }

    /// Carries out a found entry, as its menu entry or key would.
    pub(crate) fn run_search(
        &mut self,
        action: SearchAction,
        ctx: &egui::Context,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
    ) {
        match action {
            SearchAction::Command(command) => self.run_command(command, ctx, requests),
            SearchAction::Mode(mode) => self.mode = mode,
            SearchAction::Create(shape) => self.create_shape(shape, requests),
            SearchAction::Menu(menu) => self.run_menu_action(menu, ctx, actions, requests),
            SearchAction::List(list) => self.open_menu_list(list),
            SearchAction::Shading(Some(shading)) => {
                self.viewport.options_mut().shading = shading;
            }
            SearchAction::Shading(None) => {
                let options = self.viewport.options_mut();
                options.show_edges = !options.show_edges;
            }
            SearchAction::Surface(surface) => self.viewport.options_mut().surface = surface,
            SearchAction::Camera(kind) => {
                crate::viewport::chrome::use_camera(&mut self.viewport, kind);
            }
            SearchAction::Grid(detail) => self.viewport.options_mut().grid_detail = detail,
            SearchAction::SelectTool(tool) => {
                self.set_tool(crate::transforming::Tool::Select);
                self.set_select_tool(tool);
            }
            SearchAction::About => self.about_open = true,
            SearchAction::Setting(id) => self.settings.open_at(id),
            SearchAction::Layout(layout) => self.switch_layout(layout),
            SearchAction::Paint(entry) => self.run_paint_entry(entry, ctx),
            SearchAction::GoTo(goal) => self.go_to(goal, ctx),
            SearchAction::Script(index) => {
                if let Some(command) = self.scripts.commands().get(index) {
                    let key = command.key.clone();
                    self.run_script_command(&key);
                }
            }
        }
    }

    fn run_menu_action(
        &mut self,
        action: MenuAction,
        ctx: &egui::Context,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
    ) {
        match action {
            MenuAction::New => self.ask_then(Pending::New, actions),
            MenuAction::Open => self.ask_then(Pending::Open(None), actions),
            MenuAction::Save => actions.push(WorkbenchAction::Save {
                path: self.file.path.clone(),
            }),
            MenuAction::SaveAs => actions.push(WorkbenchAction::Save { path: None }),
            MenuAction::Import => actions.push(WorkbenchAction::Import { path: None }),
            MenuAction::Export => self.exporting.open = true,
            MenuAction::CheckForBaking => self.baking.open = true,
            MenuAction::LookWrong => self.look_wrong.open = true,
            MenuAction::Settings => self.settings.open(),
            MenuAction::Keys => self.shortcuts.open = true,
            MenuAction::Manual => self.open_manual(ctx),
            MenuAction::Glossary => self.open_glossary(ctx),
            MenuAction::ReportProblem => self.start_report(),
            MenuAction::GoToMessage => self.go_to_news(ctx),
            MenuAction::DoIt => self.attributes.by_number.do_it = true,
            MenuAction::TypeAmount => self.go_to_the_amount(),
            MenuAction::Undo => requests.push(DocRequest::Undo),
            MenuAction::Redo => requests.push(DocRequest::Redo),
            MenuAction::SelectAll => self.select_requests.push(SelectRequest::All),
            MenuAction::SelectNothing => self.select_requests.push(SelectRequest::Clear),
            MenuAction::InvertSelection => self.select_requests.push(SelectRequest::Invert),
            MenuAction::SelectConnected => self.select_requests.push(SelectRequest::Connected),
            MenuAction::SelectSeams => {
                self.mode = Mode::Edges;
                self.select_requests.push(SelectRequest::Seams);
            }
            MenuAction::SelectHardEdges => {
                self.mode = Mode::Edges;
                self.select_requests.push(SelectRequest::HardEdges);
            }
            MenuAction::SelectFlipped => {
                self.mode = Mode::Polygons;
                self.select_requests.push(SelectRequest::Flipped);
            }
            MenuAction::Hide => self.hide(Hiding::Selection),
            MenuAction::Isolate => self.hide(Hiding::Others),
            MenuAction::ShowAll => self.show_everything(),
            MenuAction::UvEditor => self.toggle_uv_editor(),
            MenuAction::ShowHardEdges => {
                let options = self.viewport.options_mut();
                options.hide_hard_edges = !options.hide_hard_edges;
            }
            MenuAction::ShowSeams => {
                let options = self.viewport.options_mut();
                options.show_seams = !options.show_seams;
            }
            MenuAction::ShowNormals => {
                let options = self.viewport.options_mut();
                options.show_normals = !options.show_normals;
            }
            MenuAction::ShowCollision => {
                let options = self.viewport.options_mut();
                options.show_collision = !options.show_collision;
            }
            MenuAction::ShowTriangles => {
                let options = self.viewport.options_mut();
                options.show_triangles = !options.show_triangles;
            }
            MenuAction::HighContrast => {
                let options = self.viewport.options_mut();
                options.high_contrast = !options.high_contrast;
            }
            MenuAction::LargerInterface => {
                self.change_interface_size(crate::interface_size::Change::Larger);
            }
            MenuAction::SmallerInterface => {
                self.change_interface_size(crate::interface_size::Change::Smaller);
            }
            MenuAction::InterfaceBack => {
                self.change_interface_size(crate::interface_size::Change::Back);
            }
            MenuAction::EditPivot => self.toggle_edit_pivot(),
            MenuAction::ApplyMirror => self.apply_mirror(),
            MenuAction::MakeLods => self.make_lods(requests),
            MenuAction::Group => requests.push(DocRequest::Run(scene::Command::Create(
                scene::ObjectKind::Group,
            ))),
            MenuAction::KitSizedShapes => {
                let grid = self.document.scene().kit_grid();
                requests.push(DocRequest::Run(scene::Command::SetKitGrid(
                    scene::KitGrid {
                        sized_shapes: !grid.sized_shapes,
                        ..grid
                    },
                )));
            }
            MenuAction::SnapToKitGrid => {
                let snap = &mut self.viewport.options_mut().snap;
                snap.kit_grid = !snap.kit_grid;
            }
            MenuAction::MakesSweep => {
                self.curves_make(scene::CurveSolid::Sweep(scene::Sweep::default()), requests)
            }
            MenuAction::MakesLathe => self.curves_make(
                scene::CurveSolid::Lathe(scene::LatheShape::default()),
                requests,
            ),
            MenuAction::NewMaterialGraph => {
                self.mode = Mode::Material;
                self.material.new_graph(&mut self.document, &mut self.note);
            }
            MenuAction::AddMaterialBox | MenuAction::CommentFrame => {
                self.mode = Mode::Material;
                let at = self.material.canvas_middle();
                if action == MenuAction::AddMaterialBox {
                    self.material.open_search(at, None, &self.document);
                } else {
                    self.material
                        .comment_frame(&mut self.document, at, &mut self.note);
                }
            }
            MenuAction::FindMaterialBox => {
                self.mode = Mode::Material;
                self.material.start_finding();
            }
            MenuAction::Bake => self.baker.open = true,
            MenuAction::ExportAgain => self.export_again(actions),
            MenuAction::ExportKit => self.export_kit(actions),
            MenuAction::ExportToGame => {
                if let Some(request) = self.target_request(None) {
                    actions.push(WorkbenchAction::ExportToTarget(Box::new(request)));
                }
            }
            MenuAction::Quit => self.ask_then(Pending::Quit, actions),
            MenuAction::Rename => {
                if let [id] = self.document.selection()[..] {
                    crate::layout::show_tab(&mut self.dock, crate::panel::Panel::Objects);
                    self.objects.start_rename(&self.document, id);
                }
            }
            MenuAction::CopyObjects => self.copy_objects(ctx),
            MenuAction::PasteCopies => self.paste_objects(false),
            MenuAction::PasteInstances => self.paste_objects(true),
            MenuAction::Grow => self.select_requests.push(SelectRequest::Grow(1)),
            MenuAction::Shrink => self.select_requests.push(SelectRequest::Grow(-1)),
            MenuAction::SimilarFacing => {
                self.mode = Mode::Polygons;
                self.select_requests.push(SelectRequest::SimilarFacing);
            }
            MenuAction::VisibleOnly => {
                let options = self.viewport.options_mut();
                options.select_visible_only = !options.select_visible_only;
            }
            MenuAction::LockX => self.toggle_lock(0),
            MenuAction::LockY => self.toggle_lock(1),
            MenuAction::LockZ => self.toggle_lock(2),
            MenuAction::ObjectAxes => self.toggle_axes(),
            MenuAction::Snapping => self.toggle_snapping(),
            MenuAction::Symmetry => self.toggle_symmetry(),
            MenuAction::SmoothByAngle => self.toggle_smooth_by_angle(),
            MenuAction::HardByAngle => self.run_hard_by_angle(),
            MenuAction::FixNormals => self.run_fix_facing(),
            MenuAction::SplitOff => self.run_split_off(),
            MenuAction::AddEditLayer => self.add_edit_layer(requests),
            _ => self.run_uv_or_view_action(action, actions),
        }
    }

    /// The UV menu's, the views', the panels' and the scripts' entries.
    fn run_uv_or_view_action(&mut self, action: MenuAction, actions: &mut Vec<WorkbenchAction>) {
        use crate::viewport::Frame;
        match action {
            MenuAction::AutoUnwrap => self.run_auto_unwrap(),
            MenuAction::SeamsFromHard => self.run_seams_from_hard_edges(),
            MenuAction::SuggestSeams => self.run_suggest_seams(),
            MenuAction::SeamLoop => self.run_seam_loops(false),
            MenuAction::SeamRing => self.run_seam_loops(true),
            MenuAction::MirrorSeams => self.run_mirror_seams(),
            MenuAction::SeamBrush if self.seam_brush_on() => self.stop_seam_brush(),
            MenuAction::SeamBrush => self.start_seam_brush(),
            MenuAction::PreferSeams => self.run_seam_preference(scene::SeamPreference::Prefer),
            MenuAction::NeverSeams => self.run_seam_preference(scene::SeamPreference::Never),
            MenuAction::ClearPreference => self.run_seam_preference(scene::SeamPreference::Free),
            MenuAction::SetDensity => self.run_texel_density(true),
            MenuAction::MatchDensity => self.run_texel_density(false),
            MenuAction::Orient => self.run_orient(),
            MenuAction::LatticeWarp if self.warping() => self.stop_lattice(),
            MenuAction::LatticeWarp => self.start_lattice(),
            MenuAction::LockPieces => self.run_lock(true),
            MenuAction::UnlockPieces => self.run_lock(false),
            MenuAction::MakeLightmap => self.run_make_lightmap(),
            MenuAction::ResetView => self.viewport.reset_view(),
            MenuAction::FrameAll => self.viewport.frame(Frame::All),
            MenuAction::ResetLayout => self.reset_layout(),
            MenuAction::FourViews => {
                let four = self.viewport.four_views();
                self.viewport.set_four_views(!four);
            }
            MenuAction::Cavity => {
                let options = self.viewport.options_mut();
                options.hide_cavity = !options.hide_cavity;
            }
            MenuAction::SoftCorners => {
                let options = self.viewport.options_mut();
                options.soft_corners = !options.soft_corners;
            }
            MenuAction::BakeSeams => {
                let options = self.viewport.options_mut();
                options.show_bake_seams = !options.show_bake_seams;
            }
            MenuAction::PlayerView => {
                let options = self.viewport.options_mut();
                options.player_view = !options.player_view;
            }
            MenuAction::EditLayersPanel => self.toggle_edit_layers(),
            MenuAction::LevelsPanel => self.toggle_levels(),
            MenuAction::ScriptsPanel => self.toggle_scripts_panel(),
            MenuAction::RunScript => actions.push(WorkbenchAction::RunScript { path: None }),
            MenuAction::StopScript => self.stop_script(),
            MenuAction::InstallScript => {
                actions.push(WorkbenchAction::InstallScript { path: None });
            }
            MenuAction::ScriptManager => self.scripts.manager.open = true,
            MenuAction::HeavyShape => self.add_heavy_test_shape(),
            MenuAction::SnapTo => self.start_target_pick(super::aligning::TargetUse::SnapTo),
            MenuAction::Align => self.start_target_pick(super::aligning::TargetUse::Align),
            MenuAction::FlatFromDice => {
                let options = self.viewport.options_mut();
                options.flat_from_dice = !options.flat_from_dice;
            }
            MenuAction::FrameGraph | MenuAction::FrameBoxes => {
                self.mode = Mode::Material;
                self.material
                    .frame_graph(&self.document, action == MenuAction::FrameBoxes);
            }
            MenuAction::StarterGraphs => {
                self.mode = Mode::Material;
                self.material.starters_open = true;
            }
            MenuAction::GraphLibrary => {
                self.mode = Mode::Material;
                self.material.browser.open = true;
            }
            MenuAction::Minimap => {
                self.mode = Mode::Material;
                self.material.toggle_minimap();
            }
            MenuAction::ExpandAll => self.objects.expand_all(),
            MenuAction::CollapseAll => self.objects.collapse_all(&self.document),
            _ => {}
        }
    }

    /// Why a menu entry found by the search can't be used now, if it
    /// can't.
    fn menu_not_now(&self, action: MenuAction) -> Option<String> {
        match action {
            MenuAction::MakesSweep | MenuAction::MakesLathe
                if self.selected_curves().is_empty() =>
            {
                Some(tr("Select a curve first").to_string())
            }
            MenuAction::AddMaterialBox
            | MenuAction::CommentFrame
            | MenuAction::FindMaterialBox
            | MenuAction::FrameGraph
            | MenuAction::FrameBoxes
            | MenuAction::Minimap
                if self.document.scene().graphs().is_empty() =>
            {
                Some(tr("Make a material graph first").to_string())
            }
            MenuAction::DoIt if !self.has_do_it() => {
                Some(tr("Take a tool such as Extrude or Bevel first").to_string())
            }
            MenuAction::TypeAmount if !self.has_a_number() => {
                Some(tr("Take a tool with an amount, such as Extrude or Bevel, first").to_string())
            }
            MenuAction::ExportAgain if !self.can_export_again() => {
                Some(tr("Export once first; this then repeats it").to_string())
            }
            MenuAction::ExportToGame if self.document.scene().export_target().is_none() => {
                Some(tr("Choose a game project folder in the Export window first").to_string())
            }
            MenuAction::SnapTo | MenuAction::Align if self.document.selection().is_empty() => {
                Some(tr("Select one or more objects first").to_string())
            }
            MenuAction::Rename if self.document.selection().len() != 1 => {
                Some(tr("Select one object first").to_string())
            }
            MenuAction::RunScript if self.scripts.is_running() => {
                Some(tr("A script is running: stop it first.").to_string())
            }
            MenuAction::StopScript if !self.scripts.is_running() => {
                Some(tr("No script is running").to_string())
            }
            _ => None,
        }
    }

    /// Sets what the selected curves make to `solid`'s kind (Attributes →
    /// Makes): those already making that kind keep their settings.
    fn curves_make(&mut self, solid: scene::CurveSolid, requests: &mut Vec<DocRequest>) {
        let scene = self.document.scene();
        let same = |id: &scene::ObjectId| {
            scene
                .object(*id)
                .and_then(|o| o.kind.curve())
                .is_some_and(|c| std::mem::discriminant(&c.solid) == std::mem::discriminant(&solid))
        };
        let curves = self.selected_curves();
        if curves.is_empty() {
            self.note = Some(crate::trf!("{}: select a curve first.", solid.name()));
            return;
        }
        let ids: Vec<scene::ObjectId> = curves.into_iter().filter(|id| !same(id)).collect();
        if ids.is_empty() {
            self.note = Some(crate::trf!(
                "The selected curves already make a {}.",
                solid.name().to_lowercase()
            ));
            return;
        }
        requests.push(DocRequest::Run(scene::Command::SetCurveSolid {
            ids,
            solid,
        }));
    }

    /// Make levels of detail (decision 0155): switches levels of detail on
    /// for the selected shapes, with the first one's settings.
    pub(super) fn make_lods(&mut self, requests: &mut Vec<DocRequest>) {
        let scene = self.document.scene();
        let ids: Vec<scene::ObjectId> = self
            .document
            .selection()
            .into_iter()
            .filter(|id| scene.object(*id).is_some_and(|o| o.kind.has_shape()))
            .collect();
        let Some(first) = ids.first().and_then(|id| scene.object(*id)) else {
            self.note = Some(tr("Make levels of detail: select a shape first.").into());
            return;
        };
        let lods = scene::Lods {
            on: true,
            ..first.lods.clone()
        };
        requests.push(DocRequest::Run(scene::Command::SetLods { ids, lods }));
        // Each level is set and made in the Levels panel (decision 0165).
        crate::layout::show_levels(&mut self.dock);
    }

    /// Help → User manual: opens the manual in the web browser, the copy
    /// installed with the app when there is one (decision 0297).
    pub(crate) fn open_manual(&mut self, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(manual_address(&self.info)));
        self.note = Some(tr("The user manual opens in your web browser.").into());
    }

    /// Help → Words used in the app: the manual's Concepts, its glossary.
    pub(crate) fn open_glossary(&mut self, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(glossary_address(&self.info)));
        self.note = Some(tr("The glossary opens in your web browser.").into());
    }

    /// Whether the search is open.
    #[cfg(test)]
    pub(crate) fn is_search_open(&self) -> bool {
        self.search.open
    }
}

/// Every setting, to go to in the Settings window (decision 0364): after
/// the commands, so a switch found under the same name comes first.
fn setting_entries(out: &mut Vec<SearchEntry>) {
    use crate::settings::{pages, this_project};
    let project = this_project::PAGE.sections.iter();
    let project = project.flat_map(|s| s.rows.iter().map(move |r| (&this_project::PAGE, s, *r)));
    for (page, section, row) in pages::rows().chain(project) {
        let says = if row.says().is_empty() {
            row.tip()
        } else {
            row.says()
        };
        out.push(SearchEntry {
            name: tr(row.name()).to_string(),
            place: format!(
                "{} → {}",
                tr(crate::settings::window::SETTINGS_TITLE),
                tr(page.name)
            ),
            help: tr(says).to_string(),
            words: format!("{} {}", tr(section.name), tr(row.words())),
            keys: None,
            not_now: None,
            action: SearchAction::Setting(row.id()),
        });
    }
}

/// The menu a command is in, and other words to find it by.
fn place_of(command: CommandId) -> (&'static str, &'static str) {
    use CommandId as C;
    if crate::booleans::kind_of(command).is_some() {
        return (tr("Mesh → Booleans"), tr("boolean combine merge cut"));
    }
    if crate::modifiers::kind_of(command).is_some() || command == C::GameBevel {
        return (tr("Mesh → Modifiers"), tr("modifier"));
    }
    match command {
        C::Extrude | C::Inset | C::Bevel | C::Groove | C::Bridge | C::FillHole => {
            (tr("Mesh → Build"), "")
        }
        C::Slit => (tr("Mesh → Cut and join"), tr("knife cut line")),
        C::LoopCut => (tr("Mesh → Cut and join"), tr("edge loop ring insert")),
        C::Connect | C::Weld => (tr("Mesh → Cut and join"), tr("merge join points")),
        C::DeleteElements | C::Dissolve => (tr("Mesh → Remove"), ""),
        C::QuadifyNow | C::WeldByDistanceNow => (tr("Mesh → Clean up"), ""),
        C::HardEdges | C::SoftEdges => (tr("Mesh → Shading"), tr("sharp smooth smoothing")),
        C::CreaseEdges | C::Uncrease => (tr("Mesh → Shading"), tr("subdivide sharp")),
        C::FlipNormals => (tr("Mesh → Shading"), tr("reverse facing")),
        C::MakeEditable => (tr("Mesh → Shape and object"), tr("make editable collapse")),
        C::Join => (tr("Mesh → Shape and object"), tr("merge combine attach")),
        C::MarkSeam | C::ClearSeam => (tr("UV → Seams"), ""),
        C::UvTurnLeft | C::UvTurnRight | C::UvFlipU | C::UvFlipV => {
            (tr("UV → Turn and flip"), tr("rotate mirror"))
        }
        C::Unwrap | C::Relax | C::Straighten | C::Pack => (tr("UV → Lay out"), ""),
        C::UvPin | C::UvUnpin => (tr("UV → Pieces"), ""),
        C::SizeToKitGrid => (tr("Create → Modular kit"), ""),
        C::PivotToCentre
        | C::PivotToBottomCentre
        | C::PivotToBottomCorner
        | C::PivotToTopCentre => (tr("Tools → Pivot presets"), tr("origin")),
        C::Duplicate | C::Instance | C::Delete => (tr("Edit"), tr("copy remove")),
        C::FrameSelected => (tr("View"), tr("zoom fit")),
        C::ShapeList => (tr("Command palette"), tr("primitive add")),
        C::ApplyTransforms => (tr("Tool menu"), tr("freeze reset")),
        C::UvUnfoldAcross | C::UvUnfoldUp => (tr("UV → Lay out"), tr("unwrap")),
        C::UvStitch => (tr("UV → Pieces"), tr("sew weld")),
        C::UvCut => (tr("UV → Pieces"), tr("split rip")),
        C::SculptBrush(_) => (tr("Sculpt mode"), tr("brush")),
        C::Move | C::Rotate | C::Scale | C::AllGizmos => (tr("Tools"), tr("gizmo transform")),
        _ if C::CurveHandles.members().contains(&command)
            || matches!(
                command,
                C::CurveSplit | C::CurveReverse | C::CurveOpenClose | C::CurveRound | C::CurveEven
            ) =>
        {
            (tr("Mesh → Curve"), "")
        }
        _ if command.modes() == [Mode::Sculpt] => (tr("Sculpt"), ""),
        _ if command.modes().contains(&Mode::Uv) => (tr("UV"), ""),
        // The pivot commands are in the Tools menu.
        _ if command.modes() == [Mode::Object] => (tr("Tools"), tr("pivot origin")),
        _ if command.modes().contains(&Mode::Model) => (tr("Object"), ""),
        _ => (tr("Mesh"), ""),
    }
}

/// Where Help → User manual leads: the user guide installed with the app
/// when there is one, otherwise the manual online.
pub(crate) fn manual_address(info: &crate::AppInfo) -> String {
    match &info.manual_file {
        Some(file) => file_url(file),
        None => info.manual_url.clone(),
    }
}

/// Where Help → Words used in the app leads: the guide's Concepts
/// section, or the Concepts page beside the online table of contents.
pub(crate) fn glossary_address(info: &crate::AppInfo) -> String {
    match &info.manual_file {
        Some(file) => format!("{}#concepts", file_url(file)),
        None => match info.manual_url.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/concepts.md"),
            None => info.manual_url.clone(),
        },
    }
}

/// A file's address for the web browser: `file:///C:/Program%20Files/…`.
fn file_url(path: &std::path::Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    // Windows' long-path form (\\?\C:\…, \\?\UNC\server\…).
    let text = match text.strip_prefix("//?/") {
        Some(rest) => match rest.strip_prefix("UNC/") {
            Some(share) => format!("//{share}"),
            None => rest.to_string(),
        },
        None => text,
    };
    let mut url = String::from("file://");
    if !text.starts_with('/') {
        url.push('/');
    }
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/:-._~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

#[cfg(test)]
#[path = "searching_tests.rs"]
mod tests;
