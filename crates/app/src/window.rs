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
use config::Settings;
use eframe::egui;
use render::Trouble;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use ui::{
    AppInfo, DockState, InUse, Panel, SceneTabs, TabId, ViewOptions, ViewportRenderer, Workbench,
};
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
/// Key under which the recently used projects are remembered.
const RECENT_KEY: &str = "recent_projects";
/// The nine blocks the settings were in before each was on its own
/// (decision 0363): only read, to take over what they hold.
mod blocks {
    pub(super) const VIEW: &str = "view_options";
    pub(super) const ACCENT: &str = "accent";
    pub(super) const UNITS: &str = "units";
    pub(super) const UNDO_MEMORY: &str = "undo_memory";
    pub(super) const AUTOSAVE: &str = "autosave";
    pub(super) const TOOL_MENU: &str = "tool_menu";
    pub(super) const UV: &str = "uv_tools";
    pub(super) const EXPORT: &str = "export_settings";
    pub(super) const SCRIPTS: &str = "scripts";
}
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
    name: ui::name_to_tell,
};
/// Window size on first launch, in logical pixels.
const FIRST_SIZE: [f32; 2] = [1440.0, 900.0];
/// The smallest the window may get while staying usable, in the screen's own
/// pixels.
const MIN_SIZE: [f32; 2] = [960.0, 600.0];
/// What Windows' taskbar takes of a screen, in points at 100%: the window has
/// to fit beside it.
const TASKBAR: f32 = 48.0;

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
    recent: Vec<PathBuf>,
    /// The app's own settings (decision 0363).
    settings: Settings,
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

    /// The app's settings from the blocks they were in (see [`blocks`]).
    fn settings_in_blocks(&mut self, scale: f32) -> Settings {
        let view: ViewOptions = self.get(blocks::VIEW, "").unwrap_or_default();
        let had_size = view.legacy_interface_size.is_some();
        let settings = ui::settings_in(InUse {
            view,
            accent: self
                .get(blocks::ACCENT, tr("accent colour"))
                .unwrap_or_default(),
            new_units: self.get(blocks::UNITS, tr("units")).unwrap_or_default(),
            undo_memory: self
                .get(blocks::UNDO_MEMORY, tr("undo memory"))
                .unwrap_or_default(),
            autosave: self
                .get(blocks::AUTOSAVE, tr("backup copies"))
                .unwrap_or_default(),
            tool_menu: self
                .get(blocks::TOOL_MENU, tr("tool menu"))
                .unwrap_or_default(),
            uv: self.get(blocks::UV, tr("UV settings")).unwrap_or_default(),
            export: self.get(blocks::EXPORT, tr("export")).unwrap_or_default(),
            scripts: self.get(blocks::SCRIPTS, tr("scripts")).unwrap_or_default(),
            ..InUse::default()
        });
        if had_size {
            settings
        } else {
            ui::interface_size::taken_over(settings, scale)
        }
    }
}

impl Remembered {
    /// What `storage` holds, or the standard, and what to say if some
    /// couldn't be read. `settings` are the app's own if they are kept each
    /// on its own already; else they are read from the blocks they were in.
    /// `scale` is the interface's as the drawing library remembered it,
    /// before its size was a setting (decision 0362).
    fn read(
        storage: Option<&dyn eframe::Storage>,
        settings: Option<Settings>,
        scale: f32,
    ) -> (Self, Option<String>) {
        let mut from = Reader {
            storage,
            lost: Vec::new(),
        };
        let settings = match settings {
            Some(settings) => {
                let lost = ui::unreadable(&settings).into_iter();
                from.lost.extend(lost.map(|name| (tr(name), String::new())));
                settings
            }
            None => from.settings_in_blocks(scale),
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
            recent: from
                .get(RECENT_KEY, tr("recent projects"))
                .unwrap_or_default(),
            settings,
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
    /// Whether the settings file isn't yet as this version writes it: there
    /// was none, or its settings were in blocks.
    unwritten: bool,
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
                    .with_recent_projects(r.recent)
                    .with_kept_settings(r.settings);
                // The Keys window draws the keyboard that goes with the
                // system language, until one is picked there.
                workbench.set_system_language(&sys_locale::get_locale().unwrap_or_default());
                if let Some(gpu) = &self.gpu {
                    workbench.set_graphics_card(crate::gpu::card_in_words(&gpu.adapter.get_info()));
                }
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
            SettingsFile::start(&folder, ours, self.unwritten, SETTINGS_RULES)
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
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // While the window is put away nothing is drawn, but work that was
        // begun goes on, and its end is told (decision 0368).
        let hidden = ctx.input(|i| {
            i.viewport().visible() == Some(false) || i.viewport().minimized == Some(true)
        });
        if hidden
            && let Self::Running(slot) = self
            && let Some(app) = slot.borrow_mut().as_mut()
        {
            app.work_while_hidden(ctx);
        }
    }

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

/// Keeps the window from getting smaller than [`MIN_SIZE`] real pixels,
/// whatever the interface's size (decision 0362) and whatever scale Windows
/// shows everything at: counted in the interface's points it would be twice
/// as large at 200%, more than a full HD screen has, and the window would
/// hang over its edges (decision 0368). Nor is it ever more than the screen
/// has room for. Said again when any of that changes, as when the window is
/// dragged to another screen.
fn keep_smallest_size(ctx: &egui::Context) {
    let scale = ctx.pixels_per_point();
    let (screen, frame, native) = ctx.input(|i| {
        let window = i.viewport();
        let frame = window.outer_rect.zip(window.inner_rect);
        (
            window.monitor_size,
            frame.map_or(egui::Vec2::ZERO, |(o, i)| {
                (o.size() - i.size()).max(egui::Vec2::ZERO)
            }),
            window.native_pixels_per_point.unwrap_or(1.0),
        )
    });
    let screen = screen.map(|size| size * scale);
    let smallest = smallest_size(screen, frame * scale, native);
    let id = egui::Id::new(r"the smallest size as last set");
    let now = (smallest, scale);
    if ctx.data(|d| d.get_temp::<(egui::Vec2, f32)>(id)) != Some(now) {
        ctx.data_mut(|d| d.insert_temp(id, now));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(smallest / scale));
    }
}

/// The smallest a window may get, in pixels, on a screen of `screen` pixels
/// (`None` when that can't be told) that shows everything at `native` times
/// its size, with a title bar and edges of `frame` pixels.
fn smallest_size(screen: Option<egui::Vec2>, frame: egui::Vec2, native: f32) -> egui::Vec2 {
    let wanted = egui::Vec2::from(MIN_SIZE);
    let Some(screen) = screen.filter(|s| s.is_finite() && s.min_elem() >= 1.0) else {
        return wanted;
    };
    let room = screen - frame - egui::vec2(0.0, TASKBAR * native);
    // (A screen that says something impossible gets a window all the same.)
    wanted.min(room.max(egui::Vec2::splat(200.0))).floor()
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
    let settings = opened.values.as_ref().and_then(Values::settings);
    let unwritten = settings.is_none();
    let scale = cc.egui_ctx.zoom_factor();
    // Before the settings had a file of their own, eframe kept them.
    let (remembered, lost) = match &opened.values {
        Some(values) => Remembered::read(Some(values), settings, scale),
        None => Remembered::read(cc.storage, None, scale),
    };
    let notes: Vec<String> = opened.note.into_iter().chain(lost).collect();
    let size = ui::interface_size::of(&remembered.settings);
    ui::interface_size::apply(&cc.egui_ctx, size);
    let accent = InUse::of(&remembered.settings).accent;
    let starting = Starting {
        info,
        unwritten,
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
        // Eleven keys of their own, the file's form, and the one setting
        // that isn't the standard.
        assert_eq!(values.0.len(), 11 + 1 + 1);
        let (read, note) = Remembered::read(Some(&values), values.settings(), 1.0);
        assert_eq!(note, None);
        assert_eq!(read.recent, bench.recent_projects());
        assert_eq!(read.used_colours, [[1, 2, 3]]);
        assert_eq!(read.settings, bench.kept_settings());
        assert_eq!(InUse::of(&read.settings).accent, bench.accent());
        assert!(read.layout.is_some() && read.sculpt_layout.is_some());
        // The lists two windows share can be read item by item.
        for list in SETTINGS_RULES.lists {
            let value = &values.0[list.key];
            assert!((list.items)(value).is_some(), "{}: {value}", list.key);
        }
    }

    /// The smallest size set, in pixels, for a screen of `screen` pixels at
    /// `native` times its size with the interface at `zoom`; one entry for
    /// each time it was said in `frames` frames.
    fn smallest_said(screen: [f32; 2], native: f32, zoom: f32, frames: usize) -> Vec<egui::Vec2> {
        let ctx = egui::Context::default();
        ctx.set_zoom_factor(zoom);
        said_on(&ctx, screen, native, frames)
    }

    fn said_on(
        ctx: &egui::Context,
        screen: [f32; 2],
        native: f32,
        frames: usize,
    ) -> Vec<egui::Vec2> {
        let mut said = Vec::new();
        for _ in 0..frames {
            let mut input = egui::RawInput::default();
            let scale = native * ctx.zoom_factor();
            let window = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            window.native_pixels_per_point = Some(native);
            window.monitor_size = Some(egui::Vec2::from(screen) / scale);
            let mut out = ctx.run_ui(input, |ui| keep_smallest_size(ui.ctx()));
            out.textures_delta.clear();
            let scale = out.pixels_per_point;
            for command in out.viewport_output.values().flat_map(|v| &v.commands) {
                if let egui::ViewportCommand::MinInnerSize(size) = command {
                    said.push(*size * scale);
                }
            }
        }
        said
    }

    #[test]
    fn the_smallest_window_is_the_same_in_pixels_at_every_scale() {
        // (F-302: at 200% it was 1920 x 1200, more than a full HD screen.)
        for native in [1.0, 1.25, 1.5, 2.0, 2.25] {
            for zoom in [1.0, 2.0] {
                let said = smallest_said([1920.0, 1080.0], native, zoom, 4);
                let last = said.last().unwrap();
                assert!(
                    (*last - egui::vec2(960.0, 600.0)).length() < 1.0,
                    "{native}: {last}"
                );
            }
        }
        // Said once, and again when the window is on another screen.
        let ctx = egui::Context::default();
        assert_eq!(said_on(&ctx, [1920.0, 1080.0], 1.0, 5).len(), 1);
        assert_eq!(said_on(&ctx, [3840.0, 2160.0], 2.0, 5).len(), 1);
    }

    #[test]
    fn the_smallest_window_fits_every_screen_beside_the_taskbar() {
        let screens = [
            [1366.0, 768.0],
            [1280.0, 720.0],
            [1024.0, 768.0],
            [800.0, 600.0],
            [640.0, 480.0],
            [1080.0, 1920.0],
            [3840.0, 2160.0],
        ];
        let frame = egui::vec2(16.0, 39.0);
        for screen in screens.map(egui::Vec2::from) {
            for native in [1.0, 1.5, 2.0, 3.0] {
                let least = smallest_size(Some(screen), frame * native, native);
                let taskbar = egui::vec2(0.0, TASKBAR * native);
                let whole = least + frame * native + taskbar;
                assert!(
                    whole.x <= screen.x && whole.y <= screen.y || least.y <= 200.0,
                    "{screen} at {native}: {least}"
                );
                assert!(least.x <= MIN_SIZE[0] && least.y <= MIN_SIZE[1]);
            }
        }
        let wanted = egui::Vec2::from(MIN_SIZE);
        for nonsense in [egui::Vec2::ZERO, egui::Vec2::NAN, egui::Vec2::INFINITY] {
            assert_eq!(smallest_size(Some(nonsense), frame, 1.0), wanted);
        }
        assert_eq!(smallest_size(None, frame, 1.0), wanted);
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
    fn the_keys_differ_and_do_not_name_the_app() {
        // A rename of the app must not lose anyone's settings.
        let keys = [
            LAYOUT_KEY,
            UV_LAYOUT_KEY,
            PAINT_LAYOUT_KEY,
            MATERIAL_LAYOUT_KEY,
            SCULPT_LAYOUT_KEY,
            BRUSHES_KEY,
            OWN_BOXES_KEY,
            LIBRARY_GRAPHS_KEY,
            RECIPES_KEY,
            USED_COLOURS_KEY,
            RECENT_KEY,
            blocks::VIEW,
            blocks::ACCENT,
            blocks::UNITS,
            blocks::UNDO_MEMORY,
            blocks::AUTOSAVE,
            blocks::TOOL_MENU,
            blocks::UV,
            blocks::EXPORT,
            blocks::SCRIPTS,
        ];
        for (at, key) in keys.iter().enumerate() {
            assert!(!key.contains(branding::APP_ID), "{key}");
            assert!(!keys[..at].contains(key), "{key}");
        }
    }
}
