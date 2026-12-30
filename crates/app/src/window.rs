//! The app window: opens it with eframe (winit + wgpu) and hands each
//! frame to the workbench from the `ui` crate. While the app starts, the
//! window shows a splash screen and does one step of starting up between
//! frames, saying which ([decision 0079](../../../docs/decisions/0079-splash-screen.md)).

use crate::backups::{self, Backups, Leftovers};
use crate::branding;
use crate::emergency::{Emergency, Snapshots};
use crate::file_work::FileJobs;
use crate::project;
use crate::settings_blocks;
use crate::settings_file::{self, ListRule, Rules, SettingsFile, Values, items_of};
use crate::tabs::{AllTabParts, TabParts};
use crate::updates;
use eframe::egui;
use render::Trouble;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use ui::{AppInfo, DockState, Panel, SceneTabs, TabId, ViewOptions, ViewportRenderer, Workbench};
use words::{tr, trf};

#[path = "window_lost.rs"]
mod lost;
#[path = "window_running.rs"]
mod running;
#[path = "window_updating.rs"]
mod updating;
use lost::Losses;
use updating::{SplashUpdate, Updating};

/// Key under which the panel layout is remembered between sessions.
const LAYOUT_KEY: &str = "panel_layout";
/// Key under which the UV Edit layout is remembered (decision 0096).
const UV_LAYOUT_KEY: &str = "uv_edit_layout";
/// Storage key for the Paint layout (decision 0181).
const PAINT_LAYOUT_KEY: &str = "paint_layout";
/// Where the Material layout is kept between sessions (decision 0258).
const MATERIAL_LAYOUT_KEY: &str = "material_layout";
/// Where the Sculpt layout is kept between sessions (decision 0304).
const SCULPT_LAYOUT_KEY: &str = "sculpt_layout";
/// Storage key for the person's own brushes (decision 0185).
const BRUSHES_KEY: &str = "brushes";
/// Storage key for your library of own boxes (decision 0263), each as a
/// box file's text.
const OWN_BOXES_KEY: &str = "own_boxes";
/// Storage key for the graphs kept in your library (decision 0292), each
/// as a graph file's text.
const LIBRARY_GRAPHS_KEY: &str = "library_graphs";
const RECIPES_KEY: &str = "unwrap recipes";
/// The colours painted with lately (decision 0213).
const USED_COLOURS_KEY: &str = "used_colours";
/// Key under which the viewport's display choices (such as grid detail)
/// are remembered between sessions.
const VIEW_KEY: &str = "view_options";
/// Key under which the accent colour is remembered between sessions.
const ACCENT_KEY: &str = "accent";
/// Key under which the choice of metres or centimetres is remembered.
const UNITS_KEY: &str = "units";
/// Key under which the undo memory limit is remembered.
const UNDO_MEMORY_KEY: &str = "undo_memory";
/// Key under which the recently used projects are remembered.
const RECENT_KEY: &str = "recent_projects";
/// Key under which the backup (autosave) settings are remembered.
const AUTOSAVE_KEY: &str = "autosave";
/// Key under which the tool menu's look (radial or list) is remembered.
const TOOL_MENU_KEY: &str = "tool_menu";
/// Where the UV tools' settings are kept.
const UV_SETTINGS_KEY: &str = "uv_tools";
/// Where the last export's settings are kept (decision 0122).
const EXPORT_KEY: &str = "export_settings";
/// What's set up for scripts: limits, the palette, keys, scripts turned
/// off and settings as last used (decision 0305).
const SCRIPTS_KEY: &str = "scripts";
/// What the settings file does when two windows share it
/// ([`crate::settings_file`]).
const SETTINGS_RULES: Rules = Rules {
    lists: &[
        ListRule {
            key: BRUSHES_KEY,
            items: items_of::<ui::brush_bar::BrushPreset>,
            newest_first: false,
        },
        ListRule {
            key: OWN_BOXES_KEY,
            items: items_of::<String>,
            newest_first: false,
        },
        ListRule {
            key: LIBRARY_GRAPHS_KEY,
            items: items_of::<String>,
            newest_first: false,
        },
        ListRule {
            key: RECIPES_KEY,
            items: items_of::<ui::AppRecipe>,
            newest_first: false,
        },
        ListRule {
            key: RECENT_KEY,
            items: items_of::<PathBuf>,
            newest_first: true,
        },
    ],
    told: &[
        (SCRIPTS_KEY, words::text!("scripts")),
        (AUTOSAVE_KEY, words::text!("backup copies")),
        (UNDO_MEMORY_KEY, words::text!("undo memory")),
        (UNITS_KEY, words::text!("units")),
        (TOOL_MENU_KEY, words::text!("tool menu")),
        (ACCENT_KEY, words::text!("accent colour")),
    ],
};
/// Window size on first launch, in logical pixels.
const FIRST_SIZE: [f32; 2] = [1440.0, 900.0];
/// The smallest the window may get while staying usable.
const MIN_SIZE: [f32; 2] = [960.0, 600.0];

/// The running app.
struct App {
    /// Every open project, one tab each (decision 0266).
    tabs: SceneTabs,
    /// What the app keeps for each tab: its renderer, backups and
    /// emergency copy.
    parts: AllTabParts,
    /// The window title last set, to change it only when it changes.
    title: String,
    /// Closing has been agreed (unsaved changes dealt with).
    closing: bool,
    /// The save or export being done on another thread (decision 0163),
    /// one at a time for all tabs.
    files: FileJobs,
    /// The projects and files being read.
    readings: crate::reading::Readings,
    /// The tab whose save or export it is.
    files_tab: Option<TabId>,
    /// A pen tablet, read every frame (decision 0184).
    tablet: crate::tablet::Tablet,
    /// Updates (decision 0169): looking for a newer build, and the one
    /// downloaded, if any.
    updating: Updating,
    /// The settings file, which this window shares with any other
    /// (`None`: the system has no folder for it).
    settings: Option<SettingsFile>,
    /// The recent projects last written to the settings file: a change
    /// is written at once, so Open recent keeps a project even if the app
    /// is then killed (the settings are otherwise written every 30
    /// seconds and on closing; a review found the gap).
    recent_written: Vec<PathBuf>,
    /// Whether the computer is low on memory, so tabs sleep at once
    /// (decision 0267).
    memory: crate::memory::MemoryWatch,
    /// What goes wrong on the window's graphics card (`None`: it has
    /// none).
    trouble: Option<Arc<Trouble>>,
    /// Whether the card's refusing something has been said: once is
    /// enough, as a refusal mostly comes with every frame.
    refusal_said: bool,
}

/// The shortest time the splash screen shows, so a quick start doesn't
/// just flash it.
const SPLASH_AT_LEAST: Duration = Duration::from_millis(600);

/// The settings remembered from the last session.
#[derive(Default)]
struct Remembered {
    layout: Option<DockState<Panel>>,
    uv_layout: Option<DockState<Panel>>,
    paint_layout: Option<DockState<Panel>>,
    material_layout: Option<DockState<Panel>>,
    sculpt_layout: Option<DockState<Panel>>,
    brushes: Vec<ui::brush_bar::BrushPreset>,
    /// Your library of own boxes, as box files' text (decision 0263).
    own_boxes: Vec<String>,
    /// The graphs in your library, as graph files' text (decision 0292).
    library_graphs: Vec<String>,
    recipes: Vec<ui::AppRecipe>,
    used_colours: Vec<[u8; 3]>,
    view: ViewOptions,
    accent: ui::theme::Accent,
    units: ui::Units,
    recent: Vec<PathBuf>,
    undo_memory: ui::UndoMemory,
    autosave: ui::AutosaveSettings,
    tool_menu: ui::ToolMenuSettings,
    uv: ui::UvSettings,
    export: ui::ExportSettings,
    scripts: ui::ScriptSettings,
}

/// Reads settings from where they are kept, noting what can't be read.
struct Reader<'a> {
    storage: Option<&'a dyn eframe::Storage>,
    /// Each setting with something left out, by its plain name, and where
    /// in it that was ([`settings_blocks::note`]).
    lost: Vec<(&'static str, String)>,
}

impl Reader<'_> {
    /// The setting kept as `key`, called `name`: what of it can be read,
    /// value by value if need be (decision 0362).
    fn get<T: serde::de::DeserializeOwned>(&mut self, key: &str, name: &'static str) -> Option<T> {
        let text = self.storage?.get_string(key)?;
        let read = settings_blocks::read(&text);
        self.lost
            .extend(read.lost.into_iter().map(|place| (name, place)));
        read.value
    }
}

impl Remembered {
    /// The settings in `storage`, or the standard ones, and what to say if
    /// some couldn't be read.
    fn read(storage: Option<&dyn eframe::Storage>) -> (Self, Option<String>) {
        let mut from = Reader {
            storage,
            lost: Vec::new(),
        };
        let panels = tr("panel layout");
        let read = Self {
            layout: from.get(LAYOUT_KEY, panels),
            uv_layout: from.get(UV_LAYOUT_KEY, panels),
            paint_layout: from.get(PAINT_LAYOUT_KEY, panels),
            material_layout: from.get(MATERIAL_LAYOUT_KEY, panels),
            sculpt_layout: from.get(SCULPT_LAYOUT_KEY, panels),
            brushes: from.get(BRUSHES_KEY, tr("brushes")).unwrap_or_default(),
            own_boxes: from.get(OWN_BOXES_KEY, tr("own boxes")).unwrap_or_default(),
            library_graphs: from
                .get(LIBRARY_GRAPHS_KEY, tr("library graphs"))
                .unwrap_or_default(),
            recipes: from
                .get(RECIPES_KEY, tr("unwrap recipes"))
                .unwrap_or_default(),
            used_colours: from
                .get(USED_COLOURS_KEY, tr("used colours"))
                .unwrap_or_default(),
            view: from.get(VIEW_KEY, "").unwrap_or_default(),
            accent: from
                .get(ACCENT_KEY, tr("accent colour"))
                .unwrap_or_default(),
            units: from.get(UNITS_KEY, tr("units")).unwrap_or_default(),
            recent: from
                .get(RECENT_KEY, tr("recent projects"))
                .unwrap_or_default(),
            undo_memory: from
                .get(UNDO_MEMORY_KEY, tr("undo memory"))
                .unwrap_or_default(),
            autosave: from
                .get(AUTOSAVE_KEY, tr("backup copies"))
                .unwrap_or_default(),
            tool_menu: from.get(TOOL_MENU_KEY, tr("tool menu")).unwrap_or_default(),
            uv: from
                .get(UV_SETTINGS_KEY, tr("UV settings"))
                .unwrap_or_default(),
            export: from.get(EXPORT_KEY, tr("export")).unwrap_or_default(),
            scripts: from.get(SCRIPTS_KEY, tr("scripts")).unwrap_or_default(),
        };
        let note = settings_blocks::note(&from.lost);
        (read, note)
    }
}

/// One step of starting up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// Making the viewport's renderer on the window's GPU.
    Graphics,
    /// Making the workbench with the remembered settings.
    Workbench,
    /// Opening the project given on the command line.
    Open(PathBuf),
    /// Starting backup copies, and looking for what a crash left.
    Backups,
    /// Looking for a new version, which the splash screen waits for
    /// (decision 0172).
    Updates,
}

impl Step {
    /// What the splash screen says while it happens.
    pub(crate) fn doing(&self) -> String {
        match self {
            Self::Graphics => tr("Starting the graphics…").to_string(),
            Self::Workbench => tr("Getting the workbench ready…").to_string(),
            Self::Open(path) => trf!(
                "Opening {}…",
                path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned()
                )
            ),
            Self::Backups => tr("Checking for unsaved work from last time…").to_string(),
            Self::Updates => tr("Looking for a new version…").to_string(),
        }
    }
}

/// The steps of starting up, in order, with the project at `open` if any.
pub(crate) fn steps(open: Option<PathBuf>) -> Vec<Step> {
    let mut steps = vec![Step::Graphics, Step::Workbench];
    steps.extend(open.map(Step::Open));
    steps.push(Step::Backups);
    steps.push(Step::Updates);
    steps
}

/// The app while it starts: what is done so far.
struct Starting {
    info: AppInfo,
    /// Whether there was a settings file to read.
    had_settings: bool,
    /// What to say about the settings file, if it was damaged.
    settings_note: Option<String>,
    remembered: Option<Remembered>,
    accent: ui::theme::Accent,
    steps: Vec<Step>,
    /// The next step.
    next: usize,
    /// Whether the splash screen naming the next step has been shown, so
    /// it is on screen while that step works.
    shown: bool,
    began: Instant,
    renderer: Option<Box<dyn ViewportRenderer>>,
    /// The window's GPU, for the renderers of tabs opened later.
    gpu: Option<eframe::egui_wgpu::RenderState>,
    /// What goes wrong on it.
    trouble: Option<Arc<Trouble>>,
    workbench: Option<Workbench>,
    backups: Option<Backups>,
    /// What earlier runs left behind.
    leftovers: Leftovers,
    /// Shared with the panic hook (see [`crate::emergency`]).
    emergency: Emergency,
    /// The first tab's emergency copy, a child of `emergency`.
    first_emergency: Emergency,
    /// Looking for a new version, started by the last step.
    updating: Updating,
}

impl Starting {
    /// Does `step`.
    fn run(&mut self, step: Step, frame: &eframe::Frame) {
        match step {
            Step::Graphics => {
                self.gpu = frame.wgpu_render_state().cloned();
                self.renderer = Some(crate::tabs::renderer_for(self.gpu.as_ref()));
            }
            Step::Workbench => {
                let r = self.remembered.take().unwrap_or_default();
                let mut workbench = Workbench::new(self.info.clone(), r.layout)
                    .with_uv_layout(r.uv_layout)
                    .with_paint_layout(r.paint_layout)
                    .with_material_layout(r.material_layout)
                    .with_sculpt_layout(r.sculpt_layout)
                    .with_saved_brushes(r.brushes)
                    .with_own_library(r.own_boxes)
                    .with_graph_library(r.library_graphs)
                    .with_saved_recipes(r.recipes)
                    .with_used_colours(r.used_colours)
                    .with_view_options(r.view)
                    .with_accent(r.accent)
                    .with_units(r.units)
                    .with_undo_memory(r.undo_memory)
                    .with_recent_projects(r.recent)
                    .with_autosave(r.autosave)
                    .with_tool_menu(r.tool_menu)
                    .with_uv_settings(r.uv)
                    .with_export_settings(r.export)
                    .with_script_settings(r.scripts);
                // The Keys window draws the keyboard that goes with the
                // system language, until one is picked there.
                workbench.set_system_language(&sys_locale::get_locale().unwrap_or_default());
                self.workbench = Some(workbench);
            }
            Step::Open(path) => {
                if let Some(workbench) = self.workbench.as_mut() {
                    project::open_from(workbench, path);
                }
            }
            Step::Backups => {
                if let Some(workbench) = self.workbench.as_mut() {
                    let folder = backups::folder();
                    self.leftovers = Leftovers::find(folder.as_deref(), workbench);
                    let backups = Backups::start_session(folder.as_deref(), workbench);
                    // A crash from now on saves an emergency copy here.
                    self.first_emergency
                        .set_folder(backups.folder().map(std::path::Path::to_path_buf));
                    self.backups = Some(backups);
                }
            }
            Step::Updates => {
                if let Some(workbench) = self.workbench.as_mut() {
                    self.updating.update(workbench);
                }
            }
        }
    }

    /// What the splash screen shows for updates, once every step is done
    /// (decisions 0172 and 0173).
    fn update_wait(&mut self) -> SplashUpdate {
        if self.next < self.steps.len() {
            return SplashUpdate::Done;
        }
        if let Some(workbench) = self.workbench.as_mut() {
            self.updating.update(workbench);
        }
        self.updating.splash()
    }

    /// The running app, once every step is done and the splash screen
    /// has shown long enough.
    fn finished(&mut self) -> Option<App> {
        if self.next < self.steps.len()
            || self.began.elapsed() < SPLASH_AT_LEAST
            || self.update_wait() != SplashUpdate::Done
        {
            return None;
        }
        let workbench = self.workbench.take()?;
        let recent_written = workbench.recent_projects().to_vec();
        let mut tabs = SceneTabs::new(workbench);
        let settings = eframe::storage_dir(branding::APP_ID).map(|folder| {
            let ours = running::settings_of(tabs.active());
            SettingsFile::start(&folder, ours, !self.had_settings, SETTINGS_RULES)
        });
        if let Some(note) = self.settings_note.take() {
            tabs.active_mut().set_note(note);
        }
        let first = TabParts {
            renderer: self.renderer.take()?,
            backups: self.backups.take()?,
            snapshots: Snapshots::new(self.first_emergency.clone()),
        };
        Some(App {
            settings,
            recent_written,
            memory: crate::memory::MemoryWatch::default(),
            trouble: self.trouble.take(),
            refusal_said: false,
            parts: AllTabParts::new(
                (tabs.active_id(), first),
                self.gpu.take(),
                self.emergency.clone(),
                (backups::folder(), std::mem::take(&mut self.leftovers)),
            ),
            tabs,
            title: String::new(),
            closing: false,
            files: FileJobs::default(),
            readings: Default::default(),
            files_tab: None,
            tablet: crate::tablet::Tablet::default(),
            updating: std::mem::take(&mut self.updating),
        })
    }
}

/// The app window's contents: the splash screen while starting, then the
/// app.
enum Shell {
    Starting(Box<Starting>, Slot),
    /// The app itself is in the slot, except while it draws a frame.
    Running(Slot),
}

/// Where the running app is kept between frames: outside the window, so
/// that it outlives it when the graphics card is lost ([`lost`]). Empty
/// while the app draws, so an app that crashed halfway through a frame is
/// never gone on with.
type Slot = Rc<RefCell<Option<Box<App>>>>;

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let (starting, slot) = match self {
            Self::Starting(starting, slot) => (starting, slot),
            Self::Running(slot) => {
                let Some(mut app) = slot.take() else { return };
                app.frame(ui, frame);
                slot.replace(Some(app));
                return;
            }
        };
        // The step named on screen last frame is done now, while it shows.
        if starting.shown && starting.next < starting.steps.len() {
            let step = starting.steps[starting.next].clone();
            starting.run(step, frame);
            starting.next += 1;
            starting.shown = false;
        }
        if let Some(app) = starting.finished() {
            let slot = Rc::clone(slot);
            slot.replace(Some(Box::new(app)));
            *self = Self::Running(slot);
            ui.ctx().request_repaint();
            return;
        }
        let total = starting.steps.len().max(1);
        let update = starting.update_wait();
        if starting.updating.install_now() {
            // Update now: downloaded, so the app closes and the setup
            // program installs it and opens the app again.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let (doing, progress) = match &update {
            // Waiting for the update check: a download fills the bar.
            SplashUpdate::Waiting(text, share) => (text.clone(), share.unwrap_or(1.0)),
            SplashUpdate::Asking(release) => (trf!("Build {} is available.", release.build), 1.0),
            SplashUpdate::Done => (
                starting
                    .steps
                    .get(starting.next)
                    .map_or_else(|| tr("Ready").to_string(), Step::doing),
                starting.next as f32 / total as f32,
            ),
        };
        ui::splash::show(
            ui,
            &ui::splash::SplashView {
                info: &starting.info,
                accent: starting.accent,
                doing: &doing,
                progress,
            },
        );
        if let SplashUpdate::Asking(release) = update
            && let Some(answer) = ui::splash::update_question(
                ui.ctx(),
                release.build,
                &release.page,
                &mut starting.updating.skip_box,
            )
            && let Some(workbench) = starting.workbench.as_mut()
        {
            starting.updating.answer(answer, workbench);
        }
        starting.shown = true;
        ui.ctx().request_repaint();
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        // Nothing has changed while starting: the settings stay as they were.
        if let Self::Running(slot) = self
            && let Some(app) = slot.borrow_mut().as_mut()
        {
            app.save();
        }
    }

    fn on_exit(&mut self) {
        match self {
            Self::Running(slot) => {
                // The card was lost: another window goes on with the app.
                if let Some(app) = slot.borrow_mut().as_mut()
                    && !app.wants_another_window()
                {
                    app.on_exit();
                }
            }
            Self::Starting(starting, _) => {
                starting.emergency.forget();
                if let Some(backups) = starting.backups.as_mut() {
                    backups.end();
                }
            }
        }
    }
}

/// Opens the app window and runs until it is closed, with the project at
/// `open` open, if given. A window whose graphics card is lost is opened
/// again, with everything as it was (`lost`).
///
/// Returns what to tell the person if the window could not be opened (for
/// example, no graphics driver that supports Vulkan, DirectX 12 or Metal),
/// or had to close.
pub fn run(info: AppInfo, open: Option<PathBuf>) -> Result<(), String> {
    // From here on, a crash saves the work as an emergency copy (once
    // backups have started and there is something unsaved).
    let emergency = Emergency::new();
    emergency.install();
    // Modifiers ask before they make more than there is memory for.
    scene::tell_free_memory(|| crate::platform::memory().map(|(free, _)| free));

    let slot = Slot::default();
    let mut losses = Losses::default();
    let mut outcome = {
        let (info, slot) = (info.clone(), Rc::clone(&slot));
        open_window(&info.clone(), move |cc| {
            start(cc, info, open, emergency, slot)
        })
    };
    // Each turn of this is a window whose card was lost.
    while let Some(mut app) = slot.take() {
        if !app.wants_another_window() {
            break;
        }
        match losses.another(Instant::now()) {
            Some(pause) => std::thread::sleep(pause),
            None => return Err(app.give_up()),
        }
        slot.replace(Some(app));
        let again = Rc::clone(&slot);
        outcome = open_window(&info, move |cc| {
            if let Some(app) = again.borrow_mut().as_mut() {
                app.go_on(cc);
            }
            Shell::Running(again)
        });
    }
    // An update agreed to (Restart now or Later) installs now that the
    // window has closed (decision 0169). If it can't start, there is no
    // window left to say so; the next start finds the downloaded build
    // whole and offers it again.
    if let Some(pending) = updates::take_pending() {
        let _ = pending.run();
    }
    outcome.map_err(|why| trf!("{} could not open its window: {}", branding::APP_NAME, why))
}

/// Keeps the window from getting smaller than [`MIN_SIZE`], whatever the
/// interface's size. Sizes of windows go by the interface's own points,
/// so a smallest size given once, as the window opens, would be twice as
/// large with the interface at 200%: larger than a small screen, and the
/// window would hang over its edges (decision 0362).
fn keep_smallest_size(ctx: &egui::Context) {
    let scale = ctx.zoom_factor();
    let id = egui::Id::new("the scale the smallest size was set for");
    if ctx.data(|d| d.get_temp::<f32>(id)) != Some(scale) {
        ctx.data_mut(|d| d.insert_temp(id, scale));
        let smallest = egui::Vec2::from(MIN_SIZE) / scale;
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(smallest));
    }
}

/// Opens a window with what `make` makes in it, and runs until it closes.
fn open_window(
    info: &AppInfo,
    make: impl FnOnce(&eframe::CreationContext<'_>) -> Shell,
) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{} {}", info.name, info.version))
            .with_app_id(branding::APP_ID)
            // Its smallest size is set by `keep_smallest_size`.
            .with_inner_size(FIRST_SIZE)
            .with_icon(window_icon()),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: crate::gpu::wanted(),
        ..Default::default()
    };
    // Some windowing libraries stop with a panic instead of an error when a
    // system library is missing (for example libxkbcommon-x11 on Linux).
    // Catch that and turn it into an explanation, so the app never just
    // vanishes.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // eframe keeps its storage (window size, panel layout) in a folder
        // named after this, so it uses the stable APP_ID, not the display
        // name: a rename keeps everyone's layout.
        eframe::run_native(
            branding::APP_ID,
            options,
            Box::new(move |cc| {
                ui::theme::apply(&cc.egui_ctx);
                Ok(Box::new(make(cc)))
            }),
        )
    }));
    match outcome {
        Ok(result) => result.map_err(|err| err.to_string()),
        Err(payload) => Err(explain_panic(payload.as_ref())),
    }
}

/// The app starting up in its first window.
fn start(
    cc: &eframe::CreationContext<'_>,
    info: AppInfo,
    open: Option<PathBuf>,
    emergency: Emergency,
    slot: Slot,
) -> Shell {
    let opened = eframe::storage_dir(branding::APP_ID)
        .map(|folder| settings_file::open(&folder))
        .unwrap_or_default();
    let had_settings = opened.values.is_some();
    // Before the settings had a file of their own, eframe kept them.
    let (mut remembered, lost) = match &opened.values {
        Some(values) => Remembered::read(Some(values)),
        None => Remembered::read(cc.storage),
    };
    let notes: Vec<String> = opened.note.into_iter().chain(lost).collect();
    // Before the interface's size was a setting, only the drawing library
    // remembered it (decision 0362): that size is taken over, once.
    let size = remembered
        .view
        .interface_size
        .unwrap_or_else(|| ui::interface_size::from_scale(cc.egui_ctx.zoom_factor()));
    remembered.view.interface_size = Some(size);
    ui::interface_size::apply(&cc.egui_ctx, size);
    let accent = remembered.accent;
    let starting = Starting {
        info,
        had_settings,
        settings_note: (!notes.is_empty()).then(|| notes.join(" ")),
        remembered: Some(remembered),
        accent,
        steps: steps(open),
        next: 0,
        shown: false,
        began: Instant::now(),
        renderer: None,
        gpu: None,
        trouble: lost::listen(cc),
        workbench: None,
        backups: None,
        leftovers: Leftovers::default(),
        first_emergency: emergency.child(),
        emergency,
        updating: Updating::default(),
    };
    Shell::Starting(Box::new(starting), slot)
}

/// The app's logo for the window's title bar and taskbar button
/// (decision 0171), from `assets/icon-256.png`; an empty icon (the
/// system's own) if it couldn't be read, which a test makes sure never
/// happens.
fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png"))
        .unwrap_or_default()
}

/// Turns a caught panic into a plain-language reason, adding an install
/// hint when the cause is a missing Linux system library.
fn explain_panic(payload: &(dyn std::any::Any + Send)) -> String {
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or(tr("the windowing system stopped unexpectedly"));
    if message.contains(".so") && message.contains("could not be loaded") {
        trf!(
            "{} On Linux, install the missing library with your package manager \
             (for example libxkbcommon-x11-0 and mesa-vulkan-drivers on Ubuntu).",
            message
        )
    } else {
        message.to_string()
    }
}

#[cfg(test)]
#[path = "window_settings_tests.rs"]
mod settings_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_up_says_what_it_does_in_order() {
        let plain: Vec<String> = steps(None).iter().map(Step::doing).collect();
        assert_eq!(
            plain,
            [
                "Starting the graphics…",
                "Getting the workbench ready…",
                "Checking for unsaved work from last time…",
                "Looking for a new version…",
            ]
        );
        let opening = steps(Some(PathBuf::from("/work/crate.avtl")));
        assert_eq!(opening.len(), 5);
        assert_eq!(opening[2].doing(), "Opening crate.avtl…");
        // The project opens after the workbench is made, and before the
        // backups look for what a crash left (which may offer them back).
        assert_eq!(opening[1], Step::Workbench);
        assert_eq!(opening[3], Step::Backups);
        // The update check is last: the splash screen waits for it.
        assert_eq!(opening[4], Step::Updates);
    }

    #[test]
    fn the_settings_saved_are_the_settings_read() {
        let _one = crate::one_at_a_time();
        let bench = Workbench::new(crate::app_info(), None)
            .with_recent_projects(vec!["/work/crate.avtl".into()])
            .with_used_colours(vec![[1, 2, 3]])
            .with_accent(ui::theme::Accent::Slate);
        let values = running::settings_of(&bench);
        assert_eq!(values.0.len(), 20, "every key is one of its own");
        let (read, note) = Remembered::read(Some(&values));
        assert_eq!(note, None);
        assert_eq!(read.recent, bench.recent_projects());
        assert_eq!(read.used_colours, [[1, 2, 3]]);
        assert_eq!(read.accent, bench.accent());
        assert!(read.layout.is_some() && read.sculpt_layout.is_some());
        // The lists two windows share can be read item by item.
        for list in SETTINGS_RULES.lists {
            let value = &values.0[list.key];
            assert!((list.items)(value).is_some(), "{}: {value}", list.key);
        }
        for (key, _) in SETTINGS_RULES.told {
            assert!(values.0.contains_key(*key), "{key}");
        }
    }

    #[test]
    fn missing_linux_library_gets_an_install_hint() {
        let payload: Box<dyn std::any::Any + Send> = Box::new(String::from(
            "Library libxkbcommon-x11.so could not be loaded.",
        ));
        let text = explain_panic(payload.as_ref());
        assert!(text.starts_with("Library libxkbcommon-x11.so could not be loaded."));
        assert!(text.contains("package manager"));
    }

    #[test]
    fn other_panics_are_passed_through() {
        let payload: Box<dyn std::any::Any + Send> = Box::new("surface lost");
        assert_eq!(explain_panic(payload.as_ref()), "surface lost");
    }

    #[test]
    fn unknown_panic_payloads_get_a_generic_reason() {
        let payload: Box<dyn std::any::Any + Send> = Box::new(42_u32);
        assert!(explain_panic(payload.as_ref()).contains("stopped unexpectedly"));
    }

    #[test]
    fn the_window_icon_is_the_logo() {
        let icon = window_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // The middle of the logo is its red cube's edge or the dark disc,
        // never see-through; the corners are see-through.
        let alpha = |x: usize, y: usize| icon.rgba[(y * 256 + x) * 4 + 3];
        assert_eq!(alpha(128, 128), 255);
        assert_eq!(alpha(0, 0), 0);
    }

    #[test]
    fn the_layout_key_does_not_name_the_app() {
        assert!(!LAYOUT_KEY.contains(branding::APP_ID));
        assert!(!VIEW_KEY.contains(branding::APP_ID));
        assert!(!ACCENT_KEY.contains(branding::APP_ID));
        assert_ne!(LAYOUT_KEY, VIEW_KEY);
        assert!(!UV_LAYOUT_KEY.contains(branding::APP_ID));
        assert_ne!(LAYOUT_KEY, UV_LAYOUT_KEY);
        assert_ne!(PAINT_LAYOUT_KEY, UV_LAYOUT_KEY);
        assert_ne!(PAINT_LAYOUT_KEY, LAYOUT_KEY);
        assert_ne!(MATERIAL_LAYOUT_KEY, PAINT_LAYOUT_KEY);
        assert_ne!(MATERIAL_LAYOUT_KEY, LAYOUT_KEY);
        assert_ne!(MATERIAL_LAYOUT_KEY, UV_LAYOUT_KEY);
        assert!(!BRUSHES_KEY.contains(branding::APP_ID));
        assert!(!OWN_BOXES_KEY.contains(branding::APP_ID));
        assert_ne!(OWN_BOXES_KEY, BRUSHES_KEY);
        assert!(!LIBRARY_GRAPHS_KEY.contains(branding::APP_ID));
        assert_ne!(LIBRARY_GRAPHS_KEY, OWN_BOXES_KEY);
        assert!(!USED_COLOURS_KEY.contains(branding::APP_ID));
        assert_ne!(VIEW_KEY, ACCENT_KEY);
        assert!(!RECENT_KEY.contains(branding::APP_ID));
        assert!(!AUTOSAVE_KEY.contains(branding::APP_ID));
        assert_ne!(AUTOSAVE_KEY, UNDO_MEMORY_KEY);
        assert!(!TOOL_MENU_KEY.contains(branding::APP_ID));
        assert_ne!(TOOL_MENU_KEY, AUTOSAVE_KEY);
        assert!(!UV_SETTINGS_KEY.contains(branding::APP_ID));
        assert_ne!(UV_SETTINGS_KEY, UV_LAYOUT_KEY);
        assert!(!EXPORT_KEY.contains(branding::APP_ID));
        assert_ne!(EXPORT_KEY, UV_SETTINGS_KEY);
        assert!(!SCRIPTS_KEY.contains(branding::APP_ID));
        assert_ne!(SCRIPTS_KEY, EXPORT_KEY);
    }
}
