//! The app window's contents: menu bar, palettes, docked panels, status
//! bar and the About box.

use crate::attributes::AttributesPanel;
use crate::autosave::{Autosaver, RecoveryQuestion};
use crate::components::{self, ComponentTracker};
use crate::coordinates::Interaction;
use crate::drawing::{DrawingCache, SceneSummary};
use crate::focus::{self, WithKeys};
use crate::layout::{hide_viewport_tab, restore_or_default};
use crate::objects::{DocRequest, ObjectManager};
use crate::palette::{Mode, PaletteCommand, PaletteState, command_palette, mode_palette};
use crate::panel::Panel;
use crate::panels::about_contents;
use crate::project::ProjectFile;
use crate::selecting::StrokeMemory;
use crate::settings::{SETTINGS_SHORTCUT, SettingsWindow};
use crate::shape_picker::ShapePicker;
use crate::text::tr;
use crate::theme::{self, Accent};
use crate::tool_menu::ToolMenu;
use crate::transforming::Tool;
use crate::undo_memory::UndoMemory;
use crate::units::Units;
use crate::viewport::{ViewOptions, ViewportPanel, ViewportRenderer};
use egui::accesskit::Role;
use egui::{Key, Ui};
use egui_dock::{DockArea, DockState};
use scene::{Command, Document, ObjectKind};
use selection::SelectRequest;

/// How quickly two clicks must follow each other to be a double-click, in
/// seconds: Windows' standard.
pub const DOUBLE_CLICK_SECONDS: f64 = 0.5;
pub(crate) use aligning::{ALIGN_LABEL as ALIGN_OBJECTS_LABEL, SNAP_TO_LABEL};
pub(crate) use auto_unwrap::RUN_LABEL as RUN_AUTO_UNWRAP;
pub(crate) use baker::BAKER_ENTRY;
pub(crate) use bars::{EDIT_LAYERS_ENTRY, LEVELS_ENTRY};
pub(crate) use copying::{COPY_KEYS, PASTE_INSTANCES_KEYS, PASTE_KEYS};
pub(crate) use in_words::names_in_words;
pub(crate) use lightmap::MAKE_LIGHTMAP_LABEL;
pub(crate) use modelling::average_scale;
pub(crate) use piece_settings::{LOCK_LABEL, UNLOCK_LABEL};
pub(crate) use reporting::{REPORT_ENTRY, REPORT_HELP};
pub(crate) use script_sharing::INSTALL_ENTRY;
pub(crate) use scripting::{MANAGER_ENTRY, RUN_FILE_ENTRY, SCRIPTS_PANEL_KEY};
pub(crate) use seam_preferences::{CLEAR_PREFERENCE_LABEL, NEVER_LABEL, PREFER_LABEL};
pub(crate) use seam_tools::{
    MIRROR_SEAMS_LABEL, SEAM_BRUSH_LABEL, SEAM_LOOP_LABEL, SEAM_RING_LABEL,
};
pub(crate) use seams::{SEAMS_FROM_HARD_LABEL, SUGGEST_SEAMS_LABEL};
pub(crate) use selection::VISIBLE_ONLY_HELP;
use std::path::PathBuf;
#[cfg(test)]
pub(crate) use unwrapping::UvTool;
pub(crate) use unwrapping::{
    LIVE_UNWRAP_HELP, MAX_PADDING, PADDING_BEFORE, PackQuality, STANDARD_PADDING,
    STRAIGHT_STRIPS_HELP, SeamHiding,
};
pub(crate) use unwrapping::{MATCH_DENSITY_LABEL, SET_DENSITY_LABEL};
pub(crate) use unwrapping::{
    UNFOLD_ACROSS_HELP, UNFOLD_ACROSS_LABEL, UNFOLD_UP_HELP, UNFOLD_UP_LABEL,
};
pub(crate) use uv_pieces::{CUT_HELP, CUT_LABEL, STITCH_HELP, STITCH_LABEL};
pub(crate) use uv_pieces::{LATTICE_LABEL as UV_LATTICE_LABEL, ORIENT_LABEL};
#[cfg(test)]
mod access_tests;
mod autosaving;
mod bars;
#[cfg(test)]
mod corner_tests;
mod deleted;
mod drag_keys;
#[cfg(test)]
mod drag_keys_tests;
pub(crate) mod file_work;
mod files;
mod finished;
mod heavy_shape;
mod in_words;
mod layout_buttons;
mod layouts;
mod leaning;
mod levels;
mod material_mode;
pub(crate) mod menu_lists;
mod mesh_menu;
mod news_bar;
mod preferences;
mod reporting;
mod requests;
mod script_commands;
mod script_manager;
mod script_moments;
mod script_sharing;
mod scripting;
mod sculpt_masking;
mod sculpt_page;
mod sculpt_remeshing;
mod sculpting;
pub(crate) use script_commands::{ScriptView, shown_kind};
#[cfg(test)]
mod new_window_tests;
mod sharing;
mod sleeping;
#[cfg(test)]
mod sleeping_tests;
mod small_window;
mod tabs;
mod too_big;
mod updating;
mod uv_menu;
pub use crate::paint_layers::presets::PresetKind;
pub use bars::navigation_hint;
pub use file_work::FileWork;
pub use files::DISCARD_SHORTCUT;
use files::file_name;
pub(crate) use layouts::LayoutChoice;
pub(crate) use levels::STOP_EDITING_LEVEL;
pub use news_bar::SaveTrouble;
pub use path_entry::FilePurpose;
use tabs::{PanelViewer, tab_places};
pub use updating::UpdateOffer;
pub(crate) use updating::{SKIP_HELP, SKIP_VERSION};
// The tests reach these through `super::`, as when they were defined or
// imported here.
#[cfg(test)]
use crate::autosave::AutosaveSettings;
#[cfg(test)]
pub(crate) use bars::{
    DEVELOPER_MENU, MANUAL_ENTRY, SEARCH_ENTRY, SHOW_HIDE_MENU, UV_EDITOR_ENTRY,
};
#[cfg(test)]
use egui::Modifiers;
#[cfg(test)]
pub(crate) use mesh_menu::{
    MESH_BUILD_MENU, MESH_CUT_MENU, MESH_OBJECT_MENU, MESH_REMOVE_MENU, MESH_SHADING_MENU,
};
#[cfg(test)]
use std::path::Path;
#[cfg(test)]
pub(crate) use uv_menu::{
    UV_EDITOR_UV_MENU, UV_LAY_OUT_MENU, UV_PIECES_MENU, UV_SEAMS_MENU, UV_SETTINGS_MENU,
    UV_TURN_MENU,
};

/// Facts about the program, shown in the window and the About box.
/// The app passes these in from its branding, so this crate never names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    /// Full product name, such as "Aventail 3D".
    pub name: String,
    /// Version, such as "0.0.1".
    pub version: String,
    /// The build number, when the release workflow made this build
    /// (decision 0169). Shown in Help → About, not in the title.
    pub build: Option<u32>,
    /// Where problems are written down (Help → Report a problem…).
    pub report_url: String,
    /// Where the user manual is read online (Help → User manual), when
    /// there is no copy installed with the app.
    pub manual_url: String,
    /// The user guide installed with the app (its `index.html`), when
    /// there is one: Help → User manual opens it in the browser
    /// (decision 0297).
    pub manual_file: Option<PathBuf>,
    /// The scripting folder's name, also Lua's global for the app's calls
    /// (decision 0301): `aventail`, from the app's branding.
    pub script_name: String,
    /// Your script library's folder (decision 0303), when the computer
    /// has a place for it: the Scripts panel lists and keeps scripts
    /// there, with the description files for editors outside the app.
    pub script_library: Option<PathBuf>,
    /// Your alpha library's folder (decision 0308), when the computer has
    /// a place for it: the sculpting alphas you add are kept there, for
    /// every project.
    pub alpha_library: Option<PathBuf>,
}

impl AppInfo {
    /// The version with the build number, when there is one: "0.0.1
    /// (build 3)", for Help → About and the splash screen.
    pub fn full_version(&self) -> String {
        match self.build {
            Some(build) => crate::trf!("{} (build {})", self.version, build),
            None => self.version.clone(),
        }
    }
}

/// Something the user asked for that the program around the workbench
/// must carry out (the workbench never touches files or the window itself).
#[derive(Debug, Clone, PartialEq)]
pub enum WorkbenchAction {
    /// Close the window (unsaved changes have been dealt with).
    Quit,
    /// Open `before`, the save before the damaged project at `path`, made
    /// `when` ("2 days ago"), as unsaved work of that project. Report back
    /// with [`crate::SceneTabs::recovered`] or
    /// [`Workbench::recovery_failed`].
    OpenSaveBefore {
        /// The damaged project.
        path: PathBuf,
        /// The save before it.
        before: PathBuf,
        /// How long ago it was made, in words.
        when: String,
    },
    /// Save the document to `path`, or ask where first (Save As, or a
    /// project never saved) when `None`. Report back with
    /// [`Workbench::saved`], [`Workbench::save_failed`] or
    /// [`Workbench::save_cancelled`].
    Save {
        /// Where to save, if already known.
        path: Option<PathBuf>,
    },
    /// Open the project at `path`, or ask which first when `None`. Report
    /// back with [`Workbench::opened`] or [`Workbench::open_failed`].
    Open {
        /// Which project, if already known (File → Open recent).
        path: Option<PathBuf>,
    },
    /// Open the project at `path` (or ask which first, when `None`) in a
    /// new tab, leaving this one as it is (decision 0266). The app opens
    /// it with [`crate::SceneTabs::opened_in_new_tab`], or reports a
    /// failure here with [`Workbench::open_failed`].
    OpenInNewTab {
        /// Which project, if already known (File → Open recent).
        path: Option<PathBuf>,
    },
    /// Start a new project in a new tab (decision 0266). Carried out by
    /// [`crate::SceneTabs`]; the app never sees it.
    NewTab,
    /// Close this project's tab, its unsaved changes dealt with (decision
    /// 0266). Carried out by [`crate::SceneTabs`]; the app never sees it.
    CloseTab,
    /// Save a backup copy of `document` in the background, keeping the
    /// newest `keep` copies. Report back with [`Workbench::autosaved`] or
    /// [`Workbench::autosave_failed`].
    Autosave {
        /// A copy of the document as it is now.
        document: Box<Document>,
        /// How many copies to keep.
        keep: usize,
    },
    /// Bring back the backup copy `copy` from the backups `folder` left by
    /// a crash, for the project at `project` (if it had been saved), in a
    /// tab where nothing is lost ([`crate::SceneTabs::recovered`]), or
    /// report back with [`Workbench::recovery_failed`]. The folder can go
    /// only once the work is in this run's own backups.
    Restore {
        /// The leftover backups.
        folder: PathBuf,
        /// The copy chosen.
        copy: PathBuf,
        /// The project it belongs to.
        project: Option<PathBuf>,
    },
    /// Export the scene as `request` says, asking where first when it has
    /// no path. Report back with [`Workbench::exported`] or
    /// [`Workbench::export_failed`].
    Export(Box<ExportRequest>),
    /// Ask which folder of a game project to export into (decision 0076).
    /// Report back with [`Workbench::export_folder_chosen`].
    ChooseExportFolder {
        /// Where the folder picker starts, if anywhere.
        start: Option<PathBuf>,
    },
    /// Export into the project's game project folder as `request` says.
    /// Report back with [`Workbench::target_exported`].
    ExportToTarget(Box<TargetRequest>),
    /// Export each piece as its own file as `request` says, asking for a
    /// folder first when it has none (decision 0078). Report back with
    /// [`Workbench::kit_exported`].
    ExportKit(Box<KitRequest>),
    /// Import the file at `path`, or ask which first when `None`. Report
    /// back with [`Workbench::imported`] or [`Workbench::import_failed`].
    Import {
        /// Which file, if already known.
        path: Option<PathBuf>,
    },
    /// Import the image at `path` (or ask which first, when `None`) as a
    /// paint layer on the texture set of the material `material`
    /// (decision 0177). Report back with [`Workbench::import_paint_image`]
    /// or [`Workbench::import_failed`].
    ImportPaintImage {
        /// The material whose texture set gets the layer.
        material: String,
        /// Which image file, if already known.
        path: Option<PathBuf>,
    },
    /// Read the palette file at `path` (or ask which first, when `None`)
    /// into the project's palettes (decision 0183). Report back with
    /// [`Workbench::import_palette`] or [`Workbench::import_failed`].
    ImportPalette {
        /// Which file, if already known.
        path: Option<PathBuf>,
    },
    /// Write the project's palette number `index` to `path` (or ask
    /// where first, when `None`) as a GIMP palette file, the text from
    /// [`Workbench::palette_file`]. Report back with
    /// [`Workbench::palette_exported`].
    ExportPalette {
        /// Which palette.
        index: usize,
        /// Where, if already known.
        path: Option<PathBuf>,
    },
    /// Write a preset file of `kind` to `path` (or ask where first, when
    /// `None`; decision 0206), the text from [`Workbench::preset_file`].
    /// Report back with [`Workbench::preset_saved`].
    SavePreset {
        /// What it holds.
        kind: PresetKind,
        /// Where, if already known.
        path: Option<PathBuf>,
    },
    /// Write the box file of your own box (decision 0263) to `path` (or
    /// ask where first, when `None`), the name and text from
    /// [`Workbench::box_file`]. Report back with
    /// [`Workbench::box_file_saved`].
    SaveBoxFile {
        /// Where, if already known.
        path: Option<PathBuf>,
    },
    /// Read the box file at `path` (or ask which first, when `None`) into
    /// your library. Report back with [`Workbench::load_box_file`] or
    /// [`Workbench::import_failed`].
    LoadBoxFile {
        /// Which file, if already known.
        path: Option<PathBuf>,
    },
    /// Write the pack chosen in the library browser (decision 0292) to
    /// `path` (or ask where first, when `None`), the name and text from
    /// [`Workbench::pack_file`]. Report back with
    /// [`Workbench::pack_saved`].
    SavePack {
        /// Where, if already known.
        path: Option<PathBuf>,
    },
    /// Read the pack, graph file or box file at `path` (or ask which
    /// first, when `None`) into your library. Report back with
    /// [`Workbench::bring_into_library`] or [`Workbench::import_failed`].
    BringIntoLibrary {
        /// Which file, if already known.
        path: Option<PathBuf>,
    },
    /// Read the preset file at `path` (or ask which first, when `None`;
    /// decision 0206). Report back with [`Workbench::load_preset`] or
    /// [`Workbench::import_failed`].
    LoadPreset {
        /// Which file, if already known.
        path: Option<PathBuf>,
    },
    /// Choose a picture for projection painting at `path` (or ask which
    /// first, when `None`; decision 0186). Report back with
    /// [`Workbench::set_stencil`] or [`Workbench::import_failed`].
    ChooseStencil {
        /// Which picture, if already known.
        path: Option<PathBuf>,
    },
    /// Choose a texture picture of your own at `path` (or ask which
    /// first, when `None`; decision 0244). Report back with
    /// [`Workbench::set_uv_texture`] or [`Workbench::import_failed`].
    ChooseUvTexture {
        /// Which picture, if already known.
        path: Option<PathBuf>,
    },
    /// Choose a reference image for the shape canvas at `path` (or ask
    /// which first, when `None`; decision 0273). Report back with
    /// [`Workbench::set_shape_reference`] or [`Workbench::import_failed`].
    ChooseReference {
        /// Which picture, if already known.
        path: Option<PathBuf>,
    },
    /// Choose a photo or painting for an Image box at `path` (or ask
    /// which first, when `None`; decision 0284). Report back with
    /// [`Workbench::set_box_photo`] or [`Workbench::import_failed`].
    ChoosePhoto {
        /// Which picture, if already known.
        path: Option<PathBuf>,
    },
    /// Choose a small picture to add to a Stamps box at `path` (or ask
    /// which first, when `None`; decision 0285). Report back with
    /// [`Workbench::add_box_stamp`] or [`Workbench::import_failed`].
    ChooseStamp {
        /// Which picture, if already known.
        path: Option<PathBuf>,
    },
    /// Choose a picture to add as a sculpting alpha of your own at `path`
    /// (or ask which first, when `None`; decision 0308). Report back with
    /// [`Workbench::bring_in_alpha`].
    ChooseAlpha {
        /// Which picture, if already known.
        path: Option<PathBuf>,
    },
    /// Show the folder the settings file is in (the Settings window).
    OpenSettingsFolder,
    /// Keep a copy of the settings file as it is now: everything goes back
    /// to standard (decision 0364).
    KeepSettingsCopy,
    /// Open the file or folder at `path` in the program the computer uses
    /// for it (decision 0303): a script in your own editor, the script
    /// library's folder in the file browser.
    OpenOutside {
        /// What to open.
        path: PathBuf,
    },
    /// Run the script file at `path` (or ask which first, when `None`;
    /// decision 0301). The app reads nothing: it hands the path to
    /// [`Workbench::run_script_file`].
    RunScript {
        /// Which script, if already known.
        path: Option<PathBuf>,
    },
    /// Show the script file at `path` for installing in your library (or
    /// ask which first, when `None`; decision 0307). The app hands the
    /// path to [`Workbench::install_script_file`].
    InstallScript {
        /// Which script, if already known.
        path: Option<PathBuf>,
    },
    /// Export a script to `path` (or ask where first, when `None`;
    /// decision 0307), its text from [`Workbench::script_to_export`].
    /// Report back with [`Workbench::script_exported`].
    ExportScript {
        /// The script's file name.
        file: String,
        /// Whether it's one kept with the project (else your library's).
        project: bool,
        /// Where, if already known.
        path: Option<PathBuf>,
    },
    /// Choose the folder a script may read and write (decision 0307),
    /// starting at `start`; report back with
    /// [`Workbench::script_folder_chosen`].
    ChooseScriptFolder {
        /// The folder, if already known.
        path: Option<PathBuf>,
        /// Where the window starts.
        start: Option<PathBuf>,
    },
    /// Write the UV layout to `path` (or ask where first, when `None`;
    /// decision 0244), the bytes from [`Workbench::uv_layout_file`].
    /// Report back with [`Workbench::uv_layout_exported`].
    ExportUvLayout {
        /// SVG lines, rather than a PNG picture.
        svg: bool,
        /// Where, if already known.
        path: Option<PathBuf>,
    },
    /// Ask which folder to bake maps into (decision 0250). Report back with
    /// [`Workbench::bake_into`].
    ChooseBakeFolder,
    /// Ask which folder to export the Material mode's graph's textures
    /// into (decision 0262). Report back with
    /// [`Workbench::export_graph_textures_into`].
    ChooseGraphTexturesFolder,
    /// Open the project at `path` as it was last saved instead of the
    /// backups `folder` left by a crash, as opening it in a new tab does.
    /// The folder can go only once the project has opened.
    OpenAsSaved {
        /// The leftover backups.
        folder: PathBuf,
        /// The project.
        path: PathBuf,
    },
    /// Delete the backups `folder` left by a crash.
    DiscardBackups {
        /// The leftover backups.
        folder: PathBuf,
    },
    /// Install the update offered ([`Workbench::offer_update`], decision
    /// 0169): `now`, by closing the app (unsaved changes asked about as
    /// for any close), installing and opening it again; otherwise when the
    /// app is next closed.
    InstallUpdate {
        /// Restart now, rather than at the next close.
        now: bool,
    },
    /// Don't install the update offered, and don't offer that build again
    /// (Skip this version, decision 0173; [`Workbench::skipped_update`]).
    SkipUpdate,
}

/// The keys that switch to the Points, Edges and Polygons modes. Common in
/// 3D programs, and free here (Q is the Select tool, decision 0019); the
/// same key again goes back to the Model mode.
pub const MODE_KEYS: [(Key, Mode); 3] = [
    (Key::Num1, Mode::Points),
    (Key::Num2, Mode::Edges),
    (Key::Num3, Mode::Polygons),
];

/// Steps straight back to the Model mode from wherever editing has got to
/// ([decision 0057](../../../docs/decisions/0057-after-phase-4-testing.md)):
/// a Slit line is finished, a modelling tool is put away and the Points,
/// Edges or Polygons mode is left, so a click selects objects again.
pub(crate) const BACK_KEY: Key = Key::Tab;

/// The menus between Modes and View, in order: Select, Tools, Mesh and
/// UV, each filled from its own module.
const MIDDLE_MENUS: [&str; 4] = [
    crate::text!("Select"),
    crate::text!("Tools"),
    crate::text!("Mesh"),
    crate::text!("UV"),
];

/// The whole interface around the scene.
pub struct Workbench {
    info: AppInfo,
    dock: DockState<Panel>,
    /// The layouts not in use, each kept as it was left (decisions 0096
    /// and 0181).
    other_docks: layouts::KeptLayouts,
    /// The arrangement put away while a small window has all panels in one
    /// place, and what the window has room for (decision 0370).
    folded: Option<small_window::Folded>,
    fold: crate::layout::Fold,
    /// Which layout `dock` is.
    layout_choice: LayoutChoice,
    /// The UV Editor panel (decision 0096).
    uv_editor: crate::uv_editor::UvEditor,
    /// The paint brush in Paint mode (decision 0179).
    brushing: brushing::Brushing,
    /// Sculpt mode: the live sculpt and the stroke under way (decision
    /// 0304).
    sculpting: sculpting::Sculpting,
    /// Paint following the model (decision 0189).
    following: paint_following::Following,
    /// What Unwrap History keeps by itself (decision 0346).
    unwrap_history: unwrap_history::UnwrapHistory,
    /// Long work done away from the interface thread (decision 0330).
    long_work: long_work::LongWork,
    /// Layers being made from their settings.
    making: paint_gradients::Making,
    /// The Edges switch ticked by the modes (decision 0220).
    edges_switch: edges_switch::EdgesSwitch,
    /// The texture sets' baked maps (decision 0192).
    bakes: paint_bakes::Bakes,
    /// Graph fills being made on the model (decision 0261).
    graph_fills: paint_graphs::GraphFills,
    /// Seam blend layers being made (decision 0293).
    seam_blends: seam_blending::SeamBlends,
    /// The Blend seams tool (decision 0293).
    seam_picking: seam_picking::SeamPicking,
    /// The Paint layers panel (decision 0181).
    paint_layers: crate::paint_layers::PaintLayersPanel,
    /// The Material mode: the node canvas, its pictures and the preview
    /// (decision 0258).
    material: crate::material::MaterialEditor,
    /// The brush bar (decision 0185).
    brush_bar: crate::brush_bar::BrushBar,
    /// The person's own brushes, kept by the app between sessions.
    saved_brushes: Vec<crate::brush_bar::BrushPreset>,
    /// The box file being written (decision 0263).
    box_file_out: Option<fileio::own_box_file::BoxFile>,
    /// The pack being written (decision 0292): a name for it and its
    /// text.
    pack_out: Option<(String, String)>,
    /// The brush shelf's Colours tab (decision 0213).
    colour_shelf: crate::colour_shelf::ColourShelf,
    /// The shelf's tab showing: brushes or colours.
    shelf_tab: crate::colour_shelf::ShelfTab,
    /// The colours painted with lately, newest first, kept between
    /// sessions (decision 0213).
    used_colours: Vec<[u8; 3]>,
    /// Whether the tool menu shows the UV ring: chosen when it opens, by
    /// whether the mouse is over the UV Editor (decision 0097).
    uv_menu: bool,
    /// How the UV tools behave (decision 0099).
    uv_settings: unwrapping::UvSettings,
    /// The standard layout still needs Coordinates fitted to its content,
    /// which can only happen once the panels' sizes are known.
    fit_pending: bool,
    /// The menu list opened from command search, if any.
    menu_list: Option<menu_lists::MenuList>,
    /// The layout in use before the Paint, Sculpt or Material one, to go
    /// back to when its mode is left.
    layout_before_page: Option<LayoutChoice>,
    /// Whether Coordinates has the height it was fitted to, so a change
    /// of window size fits it again.
    coordinates_fitted: bool,
    /// Coordinates' height on the first frame it was known (a saved band
    /// far taller than needed is slimmed then).
    coordinates_checked: Option<f32>,
    /// Coordinates' height last frame, to tell a drag from a resize.
    coordinates_last: Option<f32>,
    /// The interface's scale when last drawn (decision 0362).
    last_scale: Option<f32>,
    /// The window's size last frame.
    last_screen: Option<egui::Vec2>,
    mode: Mode,
    /// The scene being worked on, with its undo history and selection.
    document: Document,
    objects: ObjectManager,
    /// The Edit layers panel (decision 0091).
    layers: crate::layers::LayersPanel,
    attributes: AttributesPanel,
    /// The project's units (decision 0068), for every length shown or
    /// typed this frame: read from the document as the frame starts; a
    /// change made in the panels or Settings becomes an undoable step as
    /// it ends.
    units: Units,
    /// The units a new project starts with: a preference, remembered
    /// between sessions.
    new_units: Units,
    /// How much memory the undo history may use.
    undo_memory: UndoMemory,
    /// The Settings window.
    settings: SettingsWindow,
    /// The step in the project's history that a drag in that window makes.
    settings_step: Option<u64>,
    /// What the person chose, setting by setting (decision 0363).
    chosen: config::Settings,
    /// The settings in the parts' own structs when `chosen` last took
    /// them in.
    settings_last_kept: crate::InUse,
    /// Where the project is saved, whether it has unsaved changes, and
    /// the recent projects.
    file: ProjectFile,
    /// Actions to hand to the app on the next frame (what was waiting for
    /// a save to finish).
    queued: Vec<WorkbenchAction>,
    /// Esc pressed in a number field, for the frame after its number is
    /// used.
    /// How many forgotten undo steps the status bar has already told
    /// about (it says so once, when forgetting starts).
    forgotten_told: bool,
    /// The `B` shape list.
    shape_picker: ShapePicker,
    /// The tool menu (E).
    tool_menu: ToolMenu,
    /// Command search, opened with Space (decision 0126).
    search: crate::command_search::CommandSearch,
    /// What the viewport draws, kept up to date with the document.
    drawing: DrawingCache,
    /// Polygons hidden from view (Shift + H, Ctrl + H; decision 0055).
    hidden: crate::drawing::Hidden,
    /// The objects copied for pasting (Ctrl + C, Alt + C; decision 0055).
    copied: Vec<scene::ObjectId>,
    /// The objects copied last, in this tab or another, with their own
    /// copy of everything they need, to paste in any tab (decision 0268).
    /// Shared by every tab.
    copied_objects: Option<copying::CopiedObjects>,
    /// This project's number in the run: a new one for each project
    /// opened or started, so pasting knows what was copied in it.
    project: u64,
    /// The Points, Edges and Polygons modes: the element under the mouse
    /// and what is drawn over the edited objects.
    components: ComponentTracker,
    /// Selection commands from keys and the Select menu, carried out once
    /// the frame's drawing is known.
    select_requests: Vec<SelectRequest>,
    /// What a flipping brush stroke has flipped so far.
    stroke_memory: StrokeMemory,
    /// The tool in use: selecting, or a transform gizmo.
    tool: Tool,
    /// A change typed or dragged in the Coordinates panel, in progress.
    coordinates_session: Option<transform::CoordinatesSession>,
    /// A gizmo drag in progress.
    gizmo_session: Option<crate::transforming::Session>,
    /// A modelling tool's drag (extrude, inset) in progress.
    modelling_session: Option<modelling::ModellingSession>,
    /// Whether Extrude's next drag grows strips, worked out for the
    /// scene, selection and mode it was worked out for (their revisions).
    strips_seen: Option<((u64, u64, Mode), bool)>,
    /// Where the gizmo sits, as last worked out ([`Self::placed`]): the
    /// drawing's version, the selected elements' revision and the mode.
    placed_for: Option<((u64, u64, Mode), Option<crate::transforming::Placed>)>,
    /// The selected edges' creases and bevel weights as last read.
    edge_values_seen: Option<creases::EdgeValuesSeen>,
    /// A drag editing UVs on the model, if one is going on (decision 0103).
    uv_model_drag: Option<uv_on_model::UvModelDrag>,
    /// How a tool's result by number would look, not done yet (decision
    /// 0374).
    trying: Option<by_number::Trying>,
    /// Whether something by number changed after this frame's views were
    /// drawn.
    shows_anew: bool,
    /// What the tools can choose among in the selection, as last found.
    chosen_seen: Option<by_number::ChosenSeen>,
    /// A loop cut being placed (decision 0047).
    loop_cut_session: Option<loop_cut::LoopCutSession>,
    /// A drag of the Attributes panel's Crease or Bevel weight field
    /// (decisions 0143 and 0149).
    crease_drag: Option<creases::CreaseDrag>,
    /// A slit's line being drawn (decision 0049).
    slit_session: Option<slit::SlitSession>,
    /// A curve being drawn with Draw curve (decision 0138).
    curve_session: Option<curve_drawing::CurveSession>,
    /// The mode last checked for selected curves, which have no edges or
    /// polygons of their own (decision 0138).
    curve_mode_noted: Mode,
    /// A Bridge or Weld drag in progress (decision 0051).
    pair_session: Option<joining::PairSession>,
    /// What the next click on an object is for, while one is awaited:
    /// Pivot to object (decision 0068), Snap to or Align (decision 0093).
    target_pick: Option<aligning::TargetUse>,
    /// A projection being placed (decision 0235).
    project_session: Option<projecting::ProjectSession>,
    /// The lattice over pieces in the UV Editor, while up (decision
    /// 0236).
    lattice: Option<uv_pieces::Lattice>,
    /// The UV brush, while in use (decision 0238).
    uv_brushing: Option<uv_brushes::UvBrushing>,
    /// The name typed in UV → UV sets (decision 0241).
    uv_set_name: String,
    /// File windows asked for from the menus this frame (the texture
    /// picture and the UV layout, decision 0244), handed on as actions.
    file_asks: Vec<WorkbenchAction>,
    /// The last Auto-unwrap's steps, for its window (decision 0245).
    auto_report: Option<auto_unwrap::AutoReport>,
    /// The unwrap recipes kept in the app (decision 0246).
    saved_recipes: Vec<recipes::AppRecipe>,
    /// The name typed for a new recipe.
    recipe_name: String,
    /// What the player sees of objects, kept while the shapes and the
    /// player view stay the same (decision 0247).
    player_seen: player_view::PlayerSeen,
    /// File → Bake… (decision 0250).
    baker: baker::Baker,
    /// The seam brush, while in use (decision 0234).
    seam_brush: Option<seam_tools::SeamBrush>,
    /// The cage brush, while in use (decision 0251).
    cage_brush: Option<cage::CageBrush>,
    /// The undo step the seam slider is changing while dragged, so each
    /// new place replaces the last (decision 0234).
    seam_slider_key: Option<u64>,
    /// The Align window, while open (decision 0093).
    align: Option<aligning::AlignSession>,
    /// The Align window's choices, for the next time.
    align_settings: aligning::AlignSettings,
    /// The quad menu (decision 0094).
    quad_menu: crate::quad_menu::QuadMenu,
    /// Whether the right button last went down while something was under
    /// way (so letting it go doesn't open the quad menu).
    right_press_busy: bool,
    /// What to say about a key that went to the part clicked last (decision
    /// 0375).
    whose_keys: Option<String>,
    /// The Export window and the last export (decision 0071).
    exporting: exporting::Exporting,
    /// The bake check window (decision 0077).
    baking: baking::Baking,
    pub(crate) look_wrong: look_wrong::LookWrong,
    /// The last look for paint shared by accident (decision 0214).
    shared_look: shared_paint::SharedLook,
    /// The live engine preview's state (decision 0212).
    pub(crate) live: live_preview::LivePreview,
    /// The question asked before dissolving across a sharp corner.
    dissolve_question: Option<cleaning::DissolveQuestion>,
    /// A painted material given a name that is painted already, waiting
    /// for an answer (decision 0335).
    material_name_taken: Option<material_renaming::TakenName>,
    /// Whether the tabs' own question is open over this one.
    tabs_asking: bool,
    /// The change the gizmo drag last showed, so an unchanged frame does
    /// nothing.
    gizmo_shown: Option<tools::Change>,
    /// How many transform changes have been made (each gets its own undo
    /// merge key).
    sessions: u64,
    /// The undo merge key of the kit grid being changed in the Create
    /// menu's Modular kit list, so a drag is one step (decision 0160).
    kit_key: u64,
    viewport: ViewportPanel,
    accent: Accent,
    about_open: bool,
    /// The window to type a path in when the system's file window can't
    /// open, while open.
    path_entry: Option<path_entry::PathEntry>,
    /// The keyboard shortcut viewer (Keys on the menu bar; decision 0056).
    shortcuts: shortcuts::ShortcutViewer,
    /// The keyboard guessed from the system language, drawn in the Keys
    /// window until one is picked there.
    system_keyboard: crate::KeyboardLayout,
    /// A message for the status bar, such as "Panel layout reset".
    note: Option<String>,
    /// The last note that reported something gone wrong: screen readers are
    /// told it at once.
    mistake: Option<String>,
    /// The note as last drawn, for [`status_line`].
    note_seen: status_line::NoteSeen,
    /// What was deleted last from what the app keeps: the status bar has a
    /// button to bring it back (F-514).
    last_deleted: Option<deleted::TakenOut>,
    /// The bar that stays: a save that failed, a damaged project, backup
    /// copies that can't be written (decision 0368).
    news: news_bar::NewsBar,
    /// Help → Report a problem…, and what it tells.
    reporting: reporting::Reporting,
    /// How long the work under way has taken, and the word that it ended,
    /// which stays until it is seen.
    finished: finished::Finished,
    /// The note that says how the tool in hand is used: it goes with the
    /// tool, the mode and the layout.
    tool_hint: Option<String>,
    /// The mode and layout that note was first shown in.
    hint_place: Option<(Mode, LayoutChoice)>,
    /// How many undo steps had been made before the number being dragged
    /// was taken hold of.
    steps_before_number: usize,
    /// What the graphics card had no room for in the last frame.
    too_big: crate::viewport::TooBig,
    /// A newer build offered, and what the last check found (decision
    /// 0169).
    updating: updating::Updating,
    /// Whether anything was selected last frame, to notice the selection
    /// becoming empty in an element mode (decision 0175).
    selected_before: bool,
    /// When the next backup copy is due.
    autosaver: Autosaver,
    /// Where backup copies go, to show in Settings.
    autosave_folder: Option<PathBuf>,
    /// The question asked after a crash.
    recovery: RecoveryQuestion,
    /// Whether this workbench is one tab of [`crate::SceneTabs`]
    /// (decision 0266): New and Open may then start a new tab, and Quit
    /// is asked about for every tab at once. A workbench on its own (as
    /// in most tests) works as before tabs.
    tabbed: bool,
    /// The scene tabs to draw this frame, and what was done with them,
    /// while in [`crate::SceneTabs`].
    tab_strip: Option<crate::scene_tabs::TabStrip>,
    /// Whether the tab is asleep (decision 0267): what it worked out is
    /// let go of until it is shown again.
    asleep: bool,
    /// The scripts' output, and the script running now (decision 0301).
    scripts: crate::scripts_panel::ScriptsPanel,
}

impl Workbench {
    /// A workbench with the saved panel layout, if it is usable, or the
    /// standard one.
    pub fn new(info: AppInfo, saved_layout: Option<DockState<Panel>>) -> Self {
        // (Sculpt and Paint mode show them all as they are entered.)
        sculpt::alpha::make_ahead();
        let had_saved = saved_layout.is_some();
        let (dock, note) = restore_or_default(saved_layout);
        // A saved layout keeps the user's own sizes; a new or replaced one
        // is fitted on its first frame. A saved band far taller than
        // Coordinates needs (the three-row band before decision 0126's
        // slim one) is slimmed once too: see `keep_coordinates_fitted`.
        let fit_pending = !had_saved || note.is_some();
        let scripts = crate::scripts_panel::ScriptsPanel::new(
            script::Names {
                folder: info.script_name.clone(),
                made_by: format!("{} {}", info.name, info.version),
            },
            info.script_library.clone(),
        );
        Self {
            info,
            dock,
            other_docks: layouts::KeptLayouts::default(),
            folded: None,
            fold: crate::layout::Fold::No,
            layout_choice: LayoutChoice::Standard,
            uv_editor: crate::uv_editor::UvEditor::default(),
            brushing: brushing::Brushing::default(),
            sculpting: sculpting::Sculpting::default(),
            following: Default::default(),
            unwrap_history: Default::default(),
            long_work: Default::default(),
            making: Default::default(),
            edges_switch: Default::default(),
            bakes: Default::default(),
            graph_fills: Default::default(),
            seam_blends: Default::default(),
            seam_picking: Default::default(),
            paint_layers: Default::default(),
            material: Default::default(),
            mistake: None,
            note_seen: Default::default(),
            brush_bar: Default::default(),
            saved_brushes: Vec::new(),
            last_deleted: None,
            news: Default::default(),
            reporting: Default::default(),
            finished: Default::default(),
            tool_hint: None,
            hint_place: None,
            steps_before_number: 0,
            box_file_out: None,
            pack_out: None,
            colour_shelf: Default::default(),
            shelf_tab: Default::default(),
            used_colours: Vec::new(),
            uv_menu: false,
            uv_settings: unwrapping::UvSettings::default(),
            fit_pending,
            layout_before_page: None,
            menu_list: None,
            coordinates_fitted: false,
            coordinates_checked: None,
            coordinates_last: None,
            last_scale: None,
            last_screen: None,
            mode: Mode::default(),
            document: Document::new(),
            objects: ObjectManager::default(),
            layers: crate::layers::LayersPanel::default(),
            attributes: AttributesPanel::default(),
            units: Units::default(),
            new_units: Units::default(),
            undo_memory: UndoMemory::default(),
            forgotten_told: false,
            settings: SettingsWindow::default(),
            settings_step: None,
            chosen: config::Settings::default(),
            settings_last_kept: crate::InUse::default(),
            file: ProjectFile::default(),
            queued: Vec::new(),
            shape_picker: ShapePicker::default(),
            tool_menu: ToolMenu::default(),
            search: crate::command_search::CommandSearch::default(),
            drawing: DrawingCache::default(),
            hidden: crate::drawing::Hidden::default(),
            copied: Vec::new(),
            copied_objects: None,
            project: 0,
            components: ComponentTracker::default(),
            select_requests: Vec::new(),
            stroke_memory: StrokeMemory::default(),
            tool: Tool::default(),
            gizmo_session: None,
            modelling_session: None,
            strips_seen: None,
            placed_for: None,
            edge_values_seen: None,
            uv_model_drag: None,
            trying: None,
            shows_anew: false,
            chosen_seen: None,
            loop_cut_session: None,
            crease_drag: None,
            slit_session: None,
            curve_session: None,
            curve_mode_noted: Mode::Model,
            pair_session: None,
            target_pick: None,
            project_session: None,
            lattice: None,
            uv_brushing: None,
            uv_set_name: String::from("lightmap"),
            file_asks: Vec::new(),
            auto_report: None,
            saved_recipes: Vec::new(),
            recipe_name: String::new(),
            player_seen: player_view::PlayerSeen::default(),
            baker: baker::Baker::default(),
            seam_brush: None,
            cage_brush: None,
            seam_slider_key: None,
            align: None,
            align_settings: aligning::AlignSettings::default(),
            quad_menu: crate::quad_menu::QuadMenu::default(),
            right_press_busy: false,
            whose_keys: None,
            exporting: exporting::Exporting::default(),
            baking: baking::Baking::default(),
            look_wrong: look_wrong::LookWrong::default(),
            shared_look: shared_paint::SharedLook::default(),
            live: live_preview::LivePreview::default(),
            dissolve_question: None,
            material_name_taken: None,
            tabs_asking: false,
            gizmo_shown: None,
            coordinates_session: None,
            sessions: 0,
            kit_key: 0,
            viewport: ViewportPanel::default(),
            accent: Accent::default(),
            about_open: false,
            path_entry: None,
            shortcuts: shortcuts::ShortcutViewer::default(),
            system_keyboard: crate::KeyboardLayout::default(),
            note,
            updating: updating::Updating::default(),
            selected_before: false,
            autosaver: Autosaver::default(),
            autosave_folder: None,
            recovery: RecoveryQuestion::default(),
            tabbed: false,
            tab_strip: None,
            asleep: false,
            too_big: crate::viewport::TooBig::default(),
            scripts,
        }
        .with_new_project_number()
    }

    /// The text for the window's title bar.
    pub fn window_title(&self) -> String {
        format!("{} {}", self.info.name, self.info.version)
    }

    /// The current mode (Model, Object, Points and so on).
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether the window shows the plain page: Paint mode's (decision
    /// 0223) or Sculpt mode's, made the same (decision 0311).
    pub(crate) fn plain_page(&self) -> bool {
        matches!(self.mode, Mode::Paint | Mode::Sculpt)
    }

    /// Puts a message in the status bar, for the app around the
    /// workbench (an update that couldn't be downloaded, decision 0173).
    pub fn set_note(&mut self, note: String) {
        self.note = Some(note);
    }

    /// Marks the note just made as one that says what went wrong.
    fn note_is_a_mistake(&mut self) {
        self.mistake = self.note.clone();
    }

    /// The status bar's message, if any.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// Whether the About box is showing.
    pub fn is_about_open(&self) -> bool {
        self.about_open
    }

    /// The scene being worked on.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The scene being worked on, for changing it in tests.
    #[cfg(test)]
    pub(crate) fn document_mut(&mut self) -> &mut Document {
        &mut self.document
    }

    /// The shape list's state, for tests.
    #[cfg(test)]
    pub(crate) fn shape_picker(&self) -> &ShapePicker {
        &self.shape_picker
    }

    /// The Objects panel's state, for tests.
    #[cfg(test)]
    pub(crate) fn object_manager(&self) -> &ObjectManager {
        &self.objects
    }

    /// Whether a name (an object's or a layer's) is being typed, so keys
    /// go to the text box.
    pub(crate) fn renaming(&self) -> bool {
        self.objects.is_renaming() || self.layers.is_renaming()
    }

    /// The Edit layers panel, for tests.
    #[cfg(test)]
    pub(crate) fn layers_panel(&self) -> &crate::layers::LayersPanel {
        &self.layers
    }

    /// The 3D viewport panel.
    pub fn viewport(&self) -> &ViewportPanel {
        &self.viewport
    }

    /// The 3D viewport panel, for changing it in tests.
    #[cfg(test)]
    pub(crate) fn viewport_mut(&mut self) -> &mut ViewportPanel {
        &mut self.viewport
    }

    /// The viewport's display choices, for saving between sessions.
    pub fn view_options(&self) -> ViewOptions {
        ViewOptions {
            show_edges: self.chosen_show_edges(),
            ..self.viewport.options()
        }
    }

    // ------------------------------------------------- the project file ---

    /// Draws the whole window and returns what the user asked for.
    /// `renderer` draws the 3D viewport.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        renderer: &mut dyn ViewportRenderer,
    ) -> Vec<WorkbenchAction> {
        // Shown, it is awake (decision 0267): what sleeping let go of is
        // worked out again this frame.
        if self.asleep {
            self.wake();
        }
        let mut actions = Vec::new();
        self.fit_panels(ui.ctx());
        // Windows by keys: it comes before everything else that reads keys.
        crate::focus::install(ui.ctx());
        // With the keyboard on a button, Space and Enter press it, and the
        // app's other keys go on working (decision 0375).
        let button_keys = focus::HeldForButton::hold(ui.ctx());
        self.tell_the_main_panel(ui.ctx());
        self.note_whose_keys(ui.ctx());
        self.begin_brush_frame(ui.ctx());
        let revision_at_start = self.document.revision();
        // Esc while a number is typed is the field's alone.
        crate::number_field::take_escape(ui.ctx());
        // Nor is it anyone else's while one is dragged: it puts the number
        // back, and what the drag did goes.
        if !crate::number_field::drag_under_way(ui.ctx()) {
            self.steps_before_number = self.steps_made();
        }
        // On a Mac, texts say Cmd for Ctrl (decision 0133).
        crate::text::use_mac_keys(ui.ctx().os() == egui::os::OperatingSystem::Mac);
        // And they name the brush size keys as this keyboard prints them.
        crate::text::use_brackets(self.keyboard_layout().brackets());
        ui.input_mut(|i| crate::keyboard::read_brackets_by_place(&mut i.events));
        self.interface_size_keys(ui.ctx());
        // The plain page (Paint's and Sculpt's, decision 0311) is calm: a
        // quiet slate accent whatever the chosen one, so highlights don't
        // fight the paint or the forms.
        let accent = if self.plain_page() {
            theme::Accent::Slate
        } else {
            self.accent
        };
        if theme::accent(ui.ctx()) != accent {
            theme::set_accent(ui.ctx(), accent);
        }
        // How long and how far a press may go and be a click, and which
        // keys go on while held: from here on, before anything reads them.
        crate::hands::install(ui.ctx());
        // What a running script said since the last frame, and Esc to
        // stop it (decision 0301), before any other key takes Esc; what
        // the Scripts panel asked for joins the actions straight away.
        self.poll_scripts(ui.ctx());
        self.poll_long_work(ui.ctx());
        self.watch_long_work(ui.ctx());
        self.note_hands(ui.ctx());
        // An eyedropper held and dragged takes a colour from any screen.
        self.pick_from_screens(ui.ctx());
        // While a question is asked, keys answer it and nothing behind it.
        let mut held_keys = self.keys_for_questions(ui.ctx());
        // While something is dragged, only its own keys work.
        self.keys_for_the_drag(ui.ctx());
        self.script_keys(ui);
        actions.append(&mut self.queued);
        self.update_edges_switch();
        // Remember the keys held for a press, for its click a frame later.
        let _ = crate::selecting::click_modifiers(ui.ctx());
        self.units = self.units();
        let units_shown = self.units;
        if self.file.asking.is_none() {
            // The Settings window's own keys come first: its Ctrl + Z isn't
            // the project's.
            self.settings.take_keys(ui.ctx());
            self.file_keys(ui, &mut actions);
        }
        if ui.input_mut(|i| i.consume_shortcut(&SETTINGS_SHORTCUT)) {
            if self.settings.open {
                self.settings.open = false;
            } else {
                self.settings.open();
            }
        }
        let mut requests = Vec::new();
        // The shape list goes first: while it is open, Esc closes it
        // rather than deselecting.
        // While "Save changes?" (or the dissolve question) is asked, keys
        // answer it, not the scene (nor any key press while a question is
        // open: see `questions`).
        if self.file.asking.is_none() && self.dissolve_question.is_none() {
            // Esc and Enter are the window's while one is open (decision
            // 0332).
            // So is the Esc that took the keyboard off a button or a field:
            // it doesn't deselect too (F-107).
            let theirs = self.window_takes_esc(ui.ctx()) || focus::left_by_escape(ui.ctx());
            let held = crate::dialog::HeldForWindow::hold(ui.ctx(), theirs);
            // A window open (Settings, Keys, Export…) takes the keys too: the
            // tool menu and shape list don't open over it (decision 0126).
            let typing =
                crate::focus::typing(ui.ctx()) || self.objects.is_renaming() || self.window_open();
            // Over the node canvas, its keys come first (decision 0258):
            // Space finds boxes, Delete removes them, and so on.
            if self.mode == Mode::Material {
                self.material.take_keys(ui.ctx(), typing);
            }
            if let Some(shape) = self.shape_picker.keys(ui, typing) {
                self.create_shape(shape, &mut requests);
            }
            // The tool menu next: while it is open, Esc closes it, and
            // Enter or Space use its tool. Over the UV Editor it holds the
            // UV tools.
            if !self.tool_menu.is_open() {
                self.uv_menu = self.uv_editor.has_the_keys(ui.ctx())
                    && crate::uv_editor::element_kind(self.mode).is_some();
            }
            let entries = self.tool_menu_entries();
            self.tool_menu_keys(ui, typing, &entries, &mut requests);
            self.search_keys(ui, typing);
            self.showing_keys(ui);
            self.copying_keys(ui);
            // Before the document's keys: in Paint mode Esc leaves the
            // mode instead of deselecting.
            self.paint_keys(ui);
            self.sculpt_keys(ui);
            self.seam_brush_keys(ui);
            self.cage_brush_keys(ui);
            self.projecting_keys(ui);
            self.use_lattice(ui);
            self.use_uv_brush(ui);
            self.uv_piece_keys(ui);
            self.document_keys(ui, &mut requests);
            self.mode_keys(ui);
            self.select_keys(ui);
            self.transform_keys(ui);
            self.modelling_keys(ui);
            held.give_back(ui.ctx());
        }
        button_keys.give_back(ui.ctx());

        let narrow = self.narrow(ui);
        let low = narrow && self.low(ui);
        if narrow {
            self.narrow_row(ui, low, &mut actions, &mut requests);
        } else {
            self.own_row_of_tabs(ui);
        }
        let menu_line = egui::Panel::top("menu_bar").frame(theme::menu_bar_frame());
        let mut menus = |ui: &mut Ui| {
            focus::part(ui, Role::MenuBar, tr("Menu bar"));
            // The layout buttons are taller than a menu's name: the
            // whole bar grows to fit them, so everything on it stays
            // centred (decision 0265).
            // (They aren't on it in a narrow window.)
            let buttons = crate::viewport::LayoutSwitch::Buttons;
            if !narrow && self.viewport.options().layout_switch == buttons {
                ui.spacing_mut().interact_size.y = layout_buttons::BAR_HEIGHT;
            }
            egui::MenuBar::new()
                .config(crate::dialog::menu_config())
                .ui(ui, |ui| {
                    let name = tr("Menu bar");
                    focus::in_part(ui, focus::Part::Menus, name, |ui| {
                        focus::one_stop(ui, "menus", |ui| {
                            if narrow {
                                // Those that don't fit are behind ».
                                let room = ui.available_width();
                                crate::overflow::menus(ui, room, |ui| {
                                    self.menu_bar(ui, &mut actions, &mut requests, false);
                                });
                            } else {
                                self.menu_bar(ui, &mut actions, &mut requests, true);
                            }
                        });
                    });
                });
        };
        if !low {
            menu_line.show(ui, |ui| menus(ui));
        }
        self.trust_bar(ui);
        self.news_bar(ui, &mut actions);
        let palette_state = PaletteState {
            undo: self.document.undo_label().map(str::to_string),
            redo: self.document.redo_label().map(str::to_string),
            select_tool: self.viewport.select_tool(),
            tool: self.tool,
            locked: self.viewport.options().locked,
            axes: self.viewport.options().axes,
            snapping: self.viewport.options().snap.on,
            texture_lock: self.viewport.options().texture_lock,
            symmetry: self.selected_mirror().is_some(),
            edit_pivot: self.mode == Mode::Object,
            scripts: self.palette_scripts(ui.ctx()),
        };
        // The Symmetry menu changes a copy of the selected objects' mirror
        // settings (or those kept for the next mirror), kept if it
        // changed.
        let symmetry_before = self
            .selected_mirror()
            .map_or(self.viewport.options().symmetry, crate::Symmetry::of);
        let mut symmetry = symmetry_before;
        let units = self.units;
        // The plain page, Paint's or Sculpt's, has no modelling toolbar
        // (decisions 0223 and 0311): its tools are along the viewport's
        // bottom.
        let plain = self.plain_page();
        // Nor has the Material page: nothing on it works on the canvas.
        if !plain && self.mode != Mode::Material {
            egui::Panel::top("command_palette")
                .frame(theme::palette_frame())
                .exact_size(40.0)
                .show(ui, |ui| {
                    focus::part(ui, Role::Toolbar, tr("Command palette"));
                    let name = tr("Command palette");
                    let command = focus::in_part(ui, focus::Part::Tools, name, |ui| {
                        focus::one_stop(ui, "commands", |ui| {
                            command_palette(ui, &palette_state, &mut symmetry, units)
                        })
                    });
                    if let Some(command) = command {
                        requests.push(match command {
                            PaletteCommand::SetSelectTool(tool) => {
                                self.set_tool(Tool::Select);
                                self.set_select_tool(tool);
                                return;
                            }
                            PaletteCommand::NextSelectTool => {
                                if self.tool == Tool::Select {
                                    self.next_select_tool();
                                } else {
                                    self.set_tool(Tool::Select);
                                }
                                return;
                            }
                            PaletteCommand::Tool(tool) => {
                                self.set_tool(tool);
                                return;
                            }
                            PaletteCommand::Lock(axis) => {
                                self.toggle_lock(axis);
                                return;
                            }
                            PaletteCommand::ToggleAxes => {
                                self.toggle_axes();
                                return;
                            }
                            PaletteCommand::ToggleSnapping => {
                                self.toggle_snapping();
                                return;
                            }
                            PaletteCommand::ToggleTextureLock => {
                                let options = self.viewport.options_mut();
                                options.texture_lock = !options.texture_lock;
                                self.note = Some(
                                    if options.texture_lock {
                                        tr("Texture lock is on: moved points keep the texture in place.")
                                    } else {
                                        tr("Texture lock is off: the texture stretches with moved points.")
                                    }
                                    .to_string(),
                                );
                                return;
                            }
                            PaletteCommand::ToggleSymmetry => {
                                self.toggle_symmetry();
                                return;
                            }
                            PaletteCommand::ToggleEditPivot => {
                                self.toggle_edit_pivot();
                                return;
                            }
                            PaletteCommand::ApplyMirror => {
                                self.apply_mirror();
                                return;
                            }
                            PaletteCommand::Search => {
                                self.search.open();
                                return;
                            }
                            PaletteCommand::Script(index) => {
                                if let Some(key) = self.palette_script_key(index) {
                                    self.run_script_command(&key);
                                }
                                return;
                            }
                            PaletteCommand::Unpin(index) => {
                                if let Some(key) = self.palette_script_key(index) {
                                    self.scripts.settings.set_on_palette(&key, false);
                                }
                                return;
                            }
                            PaletteCommand::Undo => DocRequest::Undo,
                            PaletteCommand::Redo => DocRequest::Redo,
                            PaletteCommand::CreateGroup => {
                                DocRequest::Run(Command::Create(ObjectKind::Group))
                            }
                            PaletteCommand::CreateShape(kind) => self.new_primitive(kind),
                        });
                    }
                });
        }
        if symmetry != symmetry_before {
            self.change_symmetry(symmetry);
        }
        egui::Panel::bottom("status_bar")
            .frame(theme::status_bar_frame())
            .exact_size(24.0)
            .show(ui, |ui| {
                focus::part(ui, Role::Status, tr("Status bar"));
                focus::read_last(ui);
                focus::in_part(ui, focus::Part::Status, tr("Status bar"), |ui| {
                    self.status_bar(ui);
                });
                self.tell_where_the_keyboard_went(ui);
            });
        // The plain page has no mode column either (decisions 0223 and
        // 0311): the layout tabs (top right) and Esc leave it. The left bar
        // stays only for the paint or sculpt tools, when Settings puts them
        // there.
        let left_bar = !plain || self.viewport.options().paint_tools_left;
        if left_bar {
            egui::Panel::left("mode_palette")
                .frame(theme::palette_frame())
                .exact_size(44.0)
                .resizable(false)
                .show(ui, |ui| {
                    focus::part(ui, Role::Toolbar, tr("Left bar"));
                    focus::in_part(ui, focus::Part::LeftBar, tr("Left bar"), |ui| {
                        ui.add_space(6.0);
                        let pick = if plain {
                            None
                        } else {
                            focus::one_stop(ui, "modes", |ui| {
                                mode_palette(ui, self.mode, self.viewport.options_mut())
                            })
                        };
                        match pick {
                            // With a modelling tool in use, picking a mode puts it
                            // away, as the mode keys do.
                            Some(crate::palette::ModePick::Mode(mode))
                                if self.tool.has_settings() =>
                            {
                                self.press_mode_key(mode);
                            }
                            Some(crate::palette::ModePick::Mode(mode)) => self.mode = mode,
                            Some(crate::palette::ModePick::Isolate) => {
                                self.hide(showing::Hiding::Others);
                            }
                            Some(crate::palette::ModePick::EditPivot) => self.toggle_edit_pivot(),
                            None => {}
                        }
                        // The paint tools, here instead of along the viewport's
                        // bottom when chosen in Settings (decision 0213).
                        if self.mode == Mode::Paint && self.viewport.options().paint_tools_left {
                            let mut hands = self.paint_hands();
                            focus::one_stop(ui, "paint tools", |ui| {
                                crate::paint_tools::column(
                                    ui,
                                    &mut self.attributes.brush,
                                    &mut hands,
                                );
                            });
                            self.set_paint_hands(hands);
                        }
                        if self.mode == Mode::Sculpt && self.viewport.options().paint_tools_left {
                            let mut hands = self.sculpt_hands();
                            focus::one_stop(ui, "sculpt tools", |ui| {
                                crate::sculpt_tools::column(ui, &mut hands);
                            });
                            self.set_sculpt_hands(hands);
                        }
                    });
                });
        }

        self.note_curve_modes();
        // What the brush did shows in this frame's views (decision 0337).
        self.paint_before_the_views(ui);
        self.try_paint_out(ui);
        let editing = components::kind_for(self.mode);
        self.prepare_sculpt(ui.ctx());
        self.show_layer_alone();
        self.drawing
            .update_with_guides(&self.document, editing, &self.hidden, &self.bakes.guides);
        // The live sculpt under a stroke (decision 0304).
        self.show_live_sculpt();
        // What a tool would make, while it is only shown (decision 0374).
        let trying = self.show_trying(ui.ctx());
        let mut summary: SceneSummary = self.drawing.summary().clone();
        if self.drawing.busy() || self.components.busy() {
            // A heavy boolean or modifier is being worked out: look again
            // shortly.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
        summary.overlay = self.components.overlay();
        self.components.freeze(
            self.gizmo_session.is_some()
                || self.coordinates_session.is_some()
                || self.modelling_session.is_some()
                || self.loop_cut_session.is_some(),
        );
        self.components.prepare(&summary.drawing);
        // A layer's colour swatch waiting for a pick: the next click on
        // the model picks for it.
        if crate::attributes::colour_picker::swatch_pick_waiting(ui.ctx()) {
            self.attributes.picking = true;
            self.brushing.picking_for_swatch = true;
        } else if self.brushing.picking_for_swatch {
            self.brushing.picking_for_swatch = false;
            self.attributes.picking = false;
        }
        if !trying {
            self.let_go_of_surfaces(&summary.drawing);
        }
        self.uv_editor.rest_while_closed(ui.ctx());
        self.update_paint_mode(&summary.drawing);
        self.update_sculpt_brush();
        self.viewport.set_plain_page(self.plain_page());
        self.update_material_mode(ui.ctx());
        self.update_box_painting();
        if let Some(colour) = self.brushing.picked_for_swatch.take() {
            crate::attributes::colour_picker::deliver_swatch_pick(ui.ctx(), colour);
        }
        let button_down = ui.input(|i| i.pointer.any_down());
        self.take_history_ask();
        // (What is only shown is nobody's shape yet: no paint follows it and
        // nothing is made from it.)
        if self.follow_paint(&summary.drawing, button_down || trying) {
            ui.ctx().request_repaint();
        }
        self.make_gradients(&summary.drawing);
        // What looks at painted shapes' surfaces waits until they are
        // ready (decision 0330).
        if !trying && self.surfaces_ready(&summary.drawing, button_down) {
            self.update_bakes(&summary.drawing, ui.ctx());
            self.update_graph_fills(&summary.drawing, ui.ctx());
            self.carry_out_seam_asks(&summary.drawing);
            self.update_seam_blends(&summary.drawing, ui.ctx());
            self.update_look_wrong(&summary.drawing);
        }
        self.open_graph_from_paint();
        self.update_shared_paint(ui.ctx());
        self.place_gizmo(&summary.drawing);
        self.place_drag_tool();
        let coordinates = self.coordinates_view(&summary.drawing);
        if focus::listened_to(ui.ctx()) {
            self.viewport.told = self.scene_in_words(&coordinates);
        }
        let mut coordinates_done = Interaction::default();
        self.attributes.tool = self.tool;
        self.attributes.track_last_edit(&self.document);
        self.attributes.extrude_grows_strips = self.extrude_grows_strips();
        self.tell_by_number();
        self.attributes.polygons_selected = self.polygons_selected_for_attributes();
        self.attributes.selected_edges = self.edge_values_for_attributes();
        self.attributes.curve.points_mode = self.mode == Mode::Points;
        self.note_level_banner();
        self.note_right_press(ui.ctx());
        // Over the UV Editor, H and Z frame there (keys stay the same,
        // decision 0095).
        self.uv_editor.take_keys(ui.ctx());
        hide_viewport_tab(&mut self.dock, self.mode == Mode::Paint);
        let rows = small_window::Rows::find(ui, &mut self.dock);
        let mut tab_chosen = None;
        let mut modifier_pick = None;
        // The UV Editor's own UV menu button (issue #115): its menu is the
        // main UV menu, drawn here where the workbench can fill it.
        let mut uv_menu_button: Option<egui::Response> = None;
        let view_options = self.viewport.options();
        // What the viewport has under the mouse, for the UV Editor to
        // light up (decision 0103).
        let viewport_hover = self.viewport.pointer().and(self.components.hovered());
        // What explaining choices in the UV Editor needs (decision 0116).
        let explain_suggest = self.suggest_options();
        // What the player sees of the shown objects, while the UV Editor
        // colours texels per screen pixel (decision 0247).
        let player_seen = self.uv_editor.player_texels().then(|| {
            for id in crate::uv_editor::shown_objects(&self.document) {
                if let Some(evaluated) = self.document.scene().evaluated(id) {
                    self.player_seen(id, &evaluated.mesh);
                }
            }
            self.player_seen.kept()
        });
        let style = theme::dock_style(ui.style().as_ref(), self.accent);
        // No modifiers palette in the UV mode: nothing on it works on UVs
        // (decision 0176); nor on the plain page (decisions 0223 and 0311).
        let palette_host = (!matches!(self.mode, Mode::Uv | Mode::Paint | Mode::Sculpt))
            .then(|| crate::layout::modifiers_palette_host(&self.dock));
        let mut paint_panes = crate::paint_area::PaintPanes::default();
        let mut brush_deleted = None;
        let tabs = tab_places(&self.dock);
        theme::dock_frame().show(ui, |ui| {
            focus::dock(ui);
            DockArea::new(&mut self.dock)
                .style(style)
                .hidable_tab_bars(true)
                .tab_context_menus(false)
                .show_close_buttons(false)
                .show_add_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(
                    ui,
                    &mut PanelViewer {
                        viewport: &mut self.viewport,
                        renderer,
                        summary: &summary,
                        document: &mut self.document,
                        objects: &mut self.objects,
                        layers: &mut self.layers,
                        modifier_pick: &mut modifier_pick,
                        uv_editor: &mut self.uv_editor,
                        paint_layers: &mut self.paint_layers,
                        material: &mut self.material,
                        export: self.exporting.remembered,
                        brush_bar: &mut self.brush_bar,
                        saved_brushes: &mut self.saved_brushes,
                        brush_deleted: &mut brush_deleted,
                        colour_shelf: &mut self.colour_shelf,
                        shelf_tab: &mut self.shelf_tab,
                        stencil_picture: self.brushing.stencil_picture(),
                        used_colours: &self.used_colours,
                        paint_panes: &mut paint_panes,
                        note: &mut self.note,
                        mode: self.mode,
                        navigation: view_options.navigation,
                        select_keys: view_options.select_keys,
                        tool: self.tool,
                        snap: view_options.snap,
                        surface: view_options.surface,
                        high_contrast: view_options.high_contrast,
                        explain: crate::uv_editor::explain::ExplainContext {
                            suggest: explain_suggest,
                        },
                        texture_groups: crate::uv_editor::checking::TextureGroups {
                            per_material: self.uv_settings.per_material,
                            per_object: self.uv_settings.per_object,
                        },
                        viewport_hover,
                        player_seen,
                        attributes: &mut self.attributes,
                        units: &mut self.units,
                        requests: &mut requests,
                        coordinates,
                        coordinates_done: &mut coordinates_done,
                        uv_menu_button: &mut uv_menu_button,
                        uv_settings: &mut self.uv_settings,
                        palette_host,
                        scripts: &mut self.scripts,
                        tabs,
                        rows,
                        tab_chosen: &mut tab_chosen,
                    },
                );
        });
        if let Some(panel) = tab_chosen {
            crate::layout::show_tab(&mut self.dock, panel);
        }
        if let Some(at) = brush_deleted {
            self.delete_brush(at);
        }
        self.say_what_is_too_big(renderer.too_big());
        // The brush bar and the paint tools over the whole painting area,
        // the viewport and the UV Editor beside it (decisions 0213 and
        // 0215).
        if self.attributes.painting
            && let Some(area) = paint_panes.area()
        {
            // The brush drop-down's list: the ready-made brushes, then
            // those kept (decision 0226).
            let brush_list: Vec<crate::brush_bar::BrushPreset> = crate::brush_bar::built_in()
                .into_iter()
                .chain(self.saved_brushes.iter().cloned())
                .collect();
            crate::paint_bar::show(
                ui.ctx(),
                area.rect,
                area.bar_top,
                &mut self.attributes,
                self.document.scene().paint().palettes(),
                &brush_list,
            );
            if !self.viewport.options().paint_tools_left {
                let mut hands = self.paint_hands();
                crate::paint_tools::show(
                    ui.ctx(),
                    area.rect,
                    &area.bottom,
                    // (Not while the UV Editor has the view's place.)
                    (paint_panes.viewport).and_then(|_| self.viewport.paint_controls()),
                    &mut self.attributes.brush,
                    &mut hands,
                );
                self.set_paint_hands(hands);
            }
        }
        // The reference picture in a corner of the Paint page's view
        // (decision 0355).
        if self.attributes.painting
            && self.mode == Mode::Paint
            && let Some(pane) = &paint_panes.viewport
        {
            self.show_reference(ui.ctx(), pane);
        }
        // Sculpt mode's brush bar over the view's top (decision 0304) and
        // its tool row along the bottom, as Paint mode's (decision 0311).
        if self.mode == Mode::Sculpt
            && let Some(pane) = &paint_panes.viewport
        {
            self.show_sculpt_page(ui.ctx(), pane);
        }
        // Over the Material editor's painting view (decision 0282): the
        // same floating brush bar and paint tools.
        if self.mode == Mode::Material
            && let Some(area) = self.material.paint.as_ref().and_then(|p| p.area)
        {
            let brush_list: Vec<crate::brush_bar::BrushPreset> = crate::brush_bar::built_in()
                .into_iter()
                .chain(self.saved_brushes.iter().cloned())
                .collect();
            crate::paint_bar::show(
                ui.ctx(),
                area,
                area.top() + crate::paint_bar::TOP_GAP,
                &mut self.attributes,
                self.document.scene().paint().palettes(),
                &brush_list,
            );
            let mut hands = crate::paint_tools::Hands {
                tool: Tool::Select,
                selecting: false,
                picking: self.attributes.picking,
            };
            crate::paint_tools::show(
                ui.ctx(),
                area,
                &[],
                None,
                &mut self.attributes.brush,
                &mut hands,
            );
            self.attributes.picking = hands.picking;
            if hands.tool != Tool::Select || hands.selecting {
                self.note = Some(
                    crate::text::tr(
                        "Select, move, rotate and scale work on models: on a painting, paint.",
                    )
                    .to_string(),
                );
            }
        }
        if let Some(button) = uv_menu_button {
            egui::Popup::menu(&button)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show_with_keys(|ui| {
                    ui.set_min_width(crate::dialog::MENU_WIDTH);
                    self.uv_menu_entries(ui, &mut requests);
                });
        }
        // A viewport menu's "All settings…" (decision 0126).
        if let Some(page) = self.viewport.take_open_settings() {
            self.settings.open_page(page);
        }
        match modifier_pick {
            Some(crate::layers::ModifierPick::AddLayer) => self.add_edit_layer(&mut requests),
            Some(crate::layers::ModifierPick::Boolean(kind)) => {
                self.run_boolean(kind, &mut requests);
            }
            Some(crate::layers::ModifierPick::Modifier(crate::commands::CommandId::GameBevel)) => {
                self.run_game_bevel();
            }
            Some(crate::layers::ModifierPick::Modifier(command)) => {
                self.run_modifier(command, &mut requests);
            }
            Some(crate::layers::ModifierPick::NotNow(why)) => self.note = Some(why),
            None => {}
        }
        if let Some(slot) = self.attributes.assign.take() {
            self.assign_material(slot);
        }
        self.carry_out_graph_asks(&mut actions);
        let picture = self.attributes.import_image.take();
        if let Some(material) = picture.or_else(|| self.paint_layers.picture_asked.take()) {
            actions.push(WorkbenchAction::ImportPaintImage {
                material,
                path: None,
            });
        }
        self.carry_out_palette_requests(&mut actions);
        self.carry_out_preset_asks(&mut actions);
        self.carry_out_box_file_asks(&mut actions);
        if let Some((at, kept)) = self.material.taken_out.take() {
            self.deleted_for_now(deleted::TakenOut::Library(at, kept));
            ui.ctx().request_repaint();
        }
        self.update_live_preview(ui.ctx(), &mut actions);
        actions.append(&mut self.file_asks);
        if std::mem::take(&mut self.paint_layers.decal_asked) {
            self.attributes
                .ask_for_picture(crate::attributes::PictureFor::Decal);
        }
        if std::mem::take(&mut self.attributes.decal_asked) {
            self.lay_picture_as_decal();
        }
        self.carry_out_reference_ask();
        if std::mem::take(&mut self.attributes.choose_stencil) {
            actions.push(WorkbenchAction::ChooseStencil { path: None });
        }
        if std::mem::take(&mut self.material.reference_asked) {
            actions.push(WorkbenchAction::ChooseReference { path: None });
        }
        if std::mem::take(&mut self.material.photo_asked) {
            actions.push(WorkbenchAction::ChoosePhoto { path: None });
        }
        if std::mem::take(&mut self.material.stamp_asked) {
            actions.push(WorkbenchAction::ChooseStamp { path: None });
        }
        if std::mem::take(&mut self.attributes.sculpt.alpha_asked) {
            actions.push(WorkbenchAction::ChooseAlpha { path: None });
        }
        if let Some(name) = self.attributes.sculpt.alpha_forget.take() {
            self.forget_alpha(&name);
        }
        self.carry_out_sculpt_asks();
        if std::mem::take(&mut self.attributes.show_levels) {
            crate::layout::show_levels(&mut self.dock);
        }
        if self.viewport.take_banner_click() {
            self.stop_editing_level(&mut requests);
        }
        if let Some((what, value, gesture)) = self.attributes.edge_value_asked.take() {
            self.set_edge_value_from_field(what, value, gesture);
        }
        if let Some(command) = self.attributes.curve.asked.take() {
            self.run_command(command, ui.ctx(), &mut requests);
        }
        // What is under the mouse now that the viewport knows where it is;
        // when that changes, draw again so the highlight follows at once.
        self.carry_out_selection(&summary.drawing);
        self.carry_out_box_brush();
        self.carry_out_brush(&summary.drawing);
        self.leave_empty_element_mode();
        self.carry_out_gizmo(ui, &summary.drawing);
        let keys = ui.input(|i| i.modifiers);
        self.carry_out_tool_drag(&summary.drawing, keys);
        self.show_loop_cut_preview(&summary.drawing, keys.command);
        if std::mem::take(&mut self.shows_anew) {
            ui.ctx().request_repaint();
        }
        self.show_projection();
        self.projection_buttons(ui);
        self.show_slit(&summary.drawing);
        self.show_curve(&summary.drawing);
        self.carry_out_coordinates(coordinates_done, &summary.drawing);
        let shown = summary.overlay.version;
        let options = self.viewport.options();
        self.components
            .set_outside_hover(self.uv_editor.under_mouse(ui.ctx()));
        self.components.set_tried(self.drawing.tried());
        let overlay = self.components.update(
            self.mode,
            &summary.drawing,
            &self.document,
            self.viewport.pointer(),
            crate::components::Guides {
                hard_edges: !options.hide_hard_edges,
                normals: options.show_normals,
                seams: options.show_seams || self.mode == Mode::Uv,
                bake_seams: options.show_bake_seams,
                cage: (self.baker.open && self.baker.show_cage).then_some(self.baker.cage),
                collision: options.show_collision,
                triangles: options.show_triangles,
            },
        );
        if overlay.version != shown {
            ui.ctx().request_repaint();
        }
        // Levels comes back beside Attributes when a shape with levels is
        // selected (decision 0165).
        self.keep_levels_panel();
        // Edit layers stays out of the way until an object with layers is
        // selected (decision 0126).
        if self.dock.find_tab(&Panel::EditLayers).is_none() {
            let scene = self.document.scene();
            let layered = self.document.selection().iter().any(|id| {
                scene
                    .object(*id)
                    .is_some_and(|o| o.stack.layers().len() > 1)
            });
            if layered {
                crate::layout::add_beside_objects(&mut self.dock, Panel::EditLayers);
            }
        }
        self.keep_coordinates_fitted(ui.ctx());

        if let Some(shape) = self.shape_picker.show(ui.ctx()) {
            self.create_shape(shape, &mut requests);
        }
        let entries = self.tool_menu_entries();
        self.tool_menu_show(ui.ctx(), &entries, &mut requests);
        self.open_quad_menu(focus::by_keys(ui.ctx()));
        self.quad_menu_show(ui.ctx(), &mut requests);
        self.menu_list_window(ui.ctx(), &mut actions, &mut requests);
        self.search_window(ui.ctx(), &mut actions, &mut requests);
        if !requests.is_empty() {
            self.carry_out(requests);
            ui.ctx().request_repaint();
        }

        self.shortcut_window(ui.ctx());
        self.auto_unwrap_window(ui.ctx());
        if self.about_open {
            let mut done = false;
            let outcome =
                crate::dialog::Dialog::new(crate::trf!("About {}", self.info.name), 460.0)
                    .id("about")
                    .show(ui.ctx(), |d| {
                        d.header(true, |_| {});
                        d.body(|ui| about_contents(ui, &self.info));
                        d.footer(None, |ui| {
                            done = crate::dialog::main_button(ui, tr("Close")).clicked();
                        });
                    });
            let (enter, escape) = crate::dialog::enter_or_escape(ui.ctx());
            if outcome.closed || done || enter || escape {
                self.about_open = false;
            }
        }

        self.report_window(ui.ctx());
        // The bake check first: opened from the Export window, it sits on
        // top of it, so Esc closes it first.
        self.settings_window(ui.ctx());
        self.bake_window(ui.ctx());
        self.baker_window(ui.ctx(), &mut actions);
        self.look_wrong_window(ui.ctx());
        // The scripts' questions are drawn with their windows; the others
        // come after every ordinary window.
        if self.scripts.asking() {
            held_keys.give_back(ui.ctx());
        }
        self.script_windows(ui.ctx());
        self.sharing_windows(ui.ctx());
        self.export_window(ui.ctx(), &mut actions);
        self.keep_units(units_shown);
        self.align_window(ui.ctx());
        // While Pivot to object, Snap to or Align waits for its click, the
        // pointer says so.
        if self.target_pick.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        held_keys.give_back(ui.ctx());
        self.dissolve_question_window(ui.ctx());
        (self.paint_layers).merge_question_window(ui.ctx(), &mut self.document, &mut self.note);
        self.material_name_window(ui.ctx());
        self.go_back_window(ui.ctx());
        self.sculpt_question_window(ui.ctx());
        self.remesh_windows(ui.ctx());
        self.update_window(ui.ctx(), &mut actions);
        self.unsaved_question(ui.ctx(), &mut actions);
        self.changed_on_disk_question(ui.ctx(), &mut actions);
        self.path_window(ui.ctx(), &mut actions);
        self.autosave_and_recovery(ui.ctx(), &mut actions);
        // Nothing is saved while the paint is behind its shapes (decision
        // 0330).
        self.hold_for_paint(&mut actions);
        // One save or export at a time (decision 0163).
        self.hold_file_actions(&mut actions);
        // Saves and exports wait for the scripts that run by themselves
        // at their moment (decision 0309); those whose scripts have ended
        // go now.
        self.hold_for_moments(&mut actions);
        let mut released = self.released_actions();
        self.hold_file_actions(&mut released);
        actions.append(&mut released);
        // The old value is back after Esc: the drag's undo step goes too.
        if crate::number_field::drag_dropped(ui.ctx()) {
            self.drop_number_drag();
        }
        // A number that couldn't be read is said, not guessed at.
        if let Some(note) = crate::number_field::take_note(ui.ctx()) {
            self.note = Some(note);
        }
        self.say_where_keys_went(ui.ctx());
        // A change made after the views were drawn (paint following the
        // model, made layers, packing) shows in the next frame: ask for it
        // now, or the window would wait for the mouse to move (a review
        // found layers taking 13 s to appear with the mouse still).
        if self.document.revision() != revision_at_start {
            ui.ctx().request_repaint();
        }
        // A steady pace for screens with a variable refresh rate
        // (decision 0231): the next frame at once, which the screen's own
        // rhythm (vsync) then paces.
        let focused = ui.input(|i| i.focused);
        let steady = self.viewport.options().steady_frames;
        let brushing = self.attributes.painting || self.mode == Mode::Sculpt;
        if steady.keeps_drawing(brushing, focused) {
            ui.ctx().request_repaint();
        }
        self.keep_changed_settings();
        actions
    }

    /// Whether one of the app's windows is open (Export, Check for baking,
    /// Settings, the keys, About): Esc closes it rather than selecting
    /// nothing.
    /// Whether a window is open that Esc closes: those that hold every key
    /// back ([`Self::window_open`]), and those one works beside (the
    /// Material page's, and Auto-unwrap's list of steps).
    fn window_takes_esc(&self, ctx: &egui::Context) -> bool {
        self.window_open()
            || self.material.window_shown(ctx)
            || self.auto_report.as_ref().is_some_and(|r| r.open)
    }

    fn window_open(&self) -> bool {
        self.update_window_shown()
            || self.exporting.open
            || self.baking.open
            || self.baker.open
            || self.look_wrong.open
            || self.menu_list.is_some()
            || self.settings.open
            || self.shortcuts.open
            || self.about_open
            || self.reporting.text.is_some()
            || self.align.is_some()
            || self.quad_menu.is_open()
            || self.search.open
            || self.path_entry.is_some()
            || self.scripts.window_open()
            || self.remesh_holds_keys()
    }
}

/// The request that creates a primitive of `kind` with standard settings.
#[cfg(test)]
mod attribute_tests;
mod auto_unwrap;
#[cfg(test)]
mod auto_unwrap_tests;
mod automation;
#[cfg(test)]
mod automation_tests;
mod bake_prep;
#[cfg(test)]
mod bake_prep_tests;
mod bake_saving;
#[cfg(test)]
mod bake_saving_tests;
mod baker;
#[cfg(test)]
mod baker_tests;
mod baking;
#[cfg(test)]
mod baking_tests;
#[cfg(test)]
mod basics_tests;
#[cfg(test)]
mod boolean_tests;
mod box_painting;
#[cfg(test)]
mod box_painting_tests;
#[cfg(test)]
mod brush_bar_tests;
#[cfg(test)]
mod brush_form_tests;
mod brush_surfaces;
#[cfg(test)]
mod brush_surfaces_tests;
mod brushing;
pub(crate) use brushing::screen_picking;
#[cfg(test)]
mod brushing_laying_tests;
#[cfg(test)]
mod brushing_tests;
mod by_number;
#[cfg(test)]
mod by_number_tests;
mod cage;
#[cfg(test)]
mod cage_tests;
#[cfg(test)]
mod channel_view_tests;
mod cleaning;
#[cfg(test)]
mod cleaning_tests;
#[cfg(test)]
mod colour_shelf_tests;
#[cfg(test)]
mod colour_tests;
mod command;
mod copying;
mod creases;
#[cfg(test)]
mod creases_tests;
mod edges_switch;
#[cfg(test)]
mod edges_switch_tests;
#[cfg(test)]
mod effect_tests;
#[cfg(test)]
mod even_strokes_tests;
#[cfg(test)]
mod everyday_tests;
pub(crate) mod exporting;
#[cfg(test)]
mod exporting_stl_tests;
#[cfg(test)]
mod exporting_tests;
#[cfg(test)]
mod extrude_settings_tests;
#[cfg(test)]
mod extrude_tests;
#[cfg(test)]
mod file_work_tests;
mod game_bevel;
#[cfg(test)]
mod game_bevel_tests;
mod graph_giving;
#[cfg(test)]
mod graph_giving_tests;
#[cfg(test)]
mod hand_press_tests;
#[cfg(test)]
mod hand_tests;
mod hardness;
#[cfg(test)]
mod hardness_tests;
#[cfg(test)]
mod image_material_tests;
#[cfg(test)]
mod in_front_tests;
mod intents;
#[cfg(test)]
mod intents_tests;
mod joining;
#[cfg(test)]
mod joining_tests;
mod kept_settings;
mod kit;
#[cfg(test)]
mod kit_tests;
#[cfg(test)]
mod last_edit_tests;
#[cfg(test)]
mod layout_buttons_tests;
#[cfg(test)]
mod leaning_tests;
mod lightmap;
#[cfg(test)]
mod lightmap_tests;
mod live_preview;
#[cfg(test)]
mod live_preview_tests;
mod long_work;
#[cfg(test)]
mod long_work_tests;
pub(crate) mod look_wrong;
mod loop_cut;
#[cfg(test)]
mod loop_cut_tests;
#[cfg(test)]
mod making_tests;
#[cfg(test)]
mod mask_fill_tests;
#[cfg(test)]
mod material_assembly_tests;
#[cfg(test)]
mod material_bypass_tests;
#[cfg(test)]
mod material_find_tests;
#[cfg(test)]
mod material_health_tests;
#[cfg(test)]
mod material_library_tests;
#[cfg(test)]
mod material_mode_tests;
#[cfg(test)]
mod material_own_tests;
#[cfg(test)]
mod material_palette_tests;
#[cfg(test)]
mod material_pixel_tests;
#[cfg(test)]
mod material_player_tests;
#[cfg(test)]
mod material_preview_options_tests;
#[cfg(test)]
mod material_preview_tests;
mod material_renaming;
#[cfg(test)]
mod material_renaming_tests;
#[cfg(test)]
mod material_shape_tests;
#[cfg(test)]
mod material_starter_tests;
#[cfg(test)]
mod material_stylised_tests;
#[cfg(test)]
mod material_tests;
#[cfg(test)]
mod material_trim_tests;
#[cfg(test)]
mod material_variation_tests;
#[cfg(test)]
mod material_variety_tests;
#[cfg(test)]
mod material_weathering_tests;
mod materials;
#[cfg(test)]
mod menu_walk_tests;
#[cfg(test)]
mod mirror_tests;
mod mirroring;
#[cfg(test)]
mod over_the_view_tests;
mod pack_values;
#[cfg(test)]
mod pack_values_tests;
#[cfg(test)]
mod page_delete_tests;
#[cfg(test)]
mod paint_area_tests;
#[cfg(test)]
mod paint_aware_tests;
mod paint_bakes;
#[cfg(test)]
mod paint_bar_tests;
pub(crate) mod paint_entries;
mod paint_following;
mod paint_gradients;
mod paint_graphs;
#[cfg(test)]
mod paint_layers_look_tests;
#[cfg(test)]
mod paint_layers_tests;
#[cfg(test)]
mod paint_page_tests;
#[cfg(test)]
mod paint_row_tests;
#[cfg(test)]
mod paint_tab_sections_tests;
#[cfg(test)]
mod paint_tab_tests;
#[cfg(test)]
mod paint_tools_left_tests;
#[cfg(test)]
mod paint_tools_tests;
mod painting;
#[cfg(test)]
mod painting_tests;
#[cfg(test)]
mod palette_label_tests;
#[cfg(test)]
mod palette_place_tests;
#[cfg(test)]
mod pen_tests;
#[cfg(test)]
mod plain_uv_tests;
mod player_view;
mod reworking;
#[cfg(test)]
mod reworking_tests;
#[cfg(test)]
mod sculpt_brush_tests;
#[cfg(test)]
mod sculpt_mask_tests;
#[cfg(test)]
mod sculpt_page_tests;
#[cfg(test)]
mod sculpt_remesh_tests;
#[cfg(test)]
mod sculpt_stroke_tests;
#[cfg(test)]
mod sculpt_tests;
#[cfg(test)]
mod seam_across_tests;
#[cfg(test)]
mod seam_blend_tests;
mod seam_blending;
#[cfg(test)]
mod seam_brush_tests;
mod seam_picking;
#[cfg(test)]
mod seam_uv_tests;
#[cfg(test)]
mod side_panel_fit_tests;
#[cfg(test)]
mod taking_back_tests;
#[cfg(test)]
mod unused_paint_tests;
pub(crate) use cage::cage_lines;
pub(crate) use intents::intent_words;
mod box_files;
#[cfg(test)]
mod pipeline_bake_tests;
#[cfg(test)]
mod player_view_tests;
#[cfg(test)]
mod preset_tests;
mod presets;
#[cfg(test)]
mod preview_bake_tests;
mod projecting;
#[cfg(test)]
mod projecting_tests;
#[cfg(test)]
mod realism_tests;
mod recipes;
#[cfg(test)]
mod recipes_tests;
#[cfg(test)]
mod reference_images;
#[cfg(test)]
mod seam_preference_tests;
mod uv_brushes;
#[cfg(test)]
mod uv_brushes_tests;
#[cfg(test)]
mod uv_controls_tests;
mod uv_pieces;
mod uv_select;
mod uv_sets;
#[cfg(test)]
mod uv_sets_tests;
mod uv_texture;
pub use recipes::AppRecipe;
#[cfg(test)]
mod decal_tests;
#[cfg(test)]
mod growing_tests;
#[cfg(test)]
mod line_tests;
#[cfg(test)]
mod merge_tests;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod screen_colour_tests;
mod seam_preferences;
mod seam_tools;
#[cfg(test)]
mod seam_tools_tests;
mod seams;
#[cfg(test)]
mod seams_tests;
#[cfg(test)]
mod shape_tests;
mod shared_paint;
#[cfg(test)]
mod shared_paint_tests;
#[cfg(test)]
mod shelf_tests;
#[cfg(test)]
mod stay_on_tests;
#[cfg(test)]
mod stencil_tests;
#[cfg(test)]
mod tiling_tests;
pub(crate) mod unwrap_history;
mod unwrapping;
#[cfg(test)]
mod uv_brushing_tests;
#[cfg(test)]
mod uv_lattice_tests;
mod uv_on_model;
#[cfg(test)]
mod uv_on_model_tests;
#[cfg(test)]
mod uv_pieces_tests;
#[cfg(test)]
mod uv_select_tests;
#[cfg(test)]
mod uv_texture_tests;
mod vertex_painting;
pub use unwrapping::{UnwrapWay, UvSettings};
#[cfg(test)]
pub(crate) use {auto_unwrap::AutoSteps, player_view::PlayerChoice};
#[cfg(test)]
mod checking_tests;
#[cfg(test)]
mod connected_tests;
#[cfg(test)]
mod density_tests;
#[cfg(test)]
mod kept_paint_tests;
#[cfg(test)]
mod pack_tests;
mod piece_settings;
#[cfg(test)]
mod piece_settings_tests;
#[cfg(test)]
mod pinning_tests;
#[cfg(test)]
mod trim_tests;
#[cfg(test)]
mod unwrapping_tests;
pub use exporting::{
    ExportChoice, ExportRequest, ExportSettings, KitOutcome, KitRequest, TargetOutcome,
    TargetRequest,
};
mod aligning;
#[cfg(test)]
mod aligning_tests;
#[cfg(test)]
mod array_tests;
#[cfg(test)]
mod axis_deform_tests;
#[cfg(test)]
mod bevel_upgrade_tests;
mod cage_editing;
#[cfg(test)]
mod collision_tests;
#[cfg(test)]
mod colour_change_tests;
mod curve_commands;
mod curve_drawing;
mod curve_editing;
#[cfg(test)]
mod curve_tests;
#[cfg(test)]
mod decimate_tests;
#[cfg(test)]
mod displace_tests;
#[cfg(test)]
mod id_clash_tests;
#[cfg(test)]
mod lattice_tests;
#[cfg(test)]
mod layer_alone_tests;
#[cfg(test)]
mod layer_dragging_tests;
#[cfg(test)]
mod layer_lock_tests;
#[cfg(test)]
mod layer_menu_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod live_bevel_tests;
#[cfg(test)]
mod lod_tests;
mod modelling;
#[cfg(test)]
mod modelling_tests;
#[cfg(test)]
mod modifier_list_tests;
#[cfg(test)]
mod modifier_tests;
mod parts;
mod path_entry;
mod pivots;
#[cfg(test)]
mod pivots_tests;
mod quad;
#[cfg(test)]
mod quad_tests;
#[cfg(test)]
mod quadify_tests;
mod quadifying;
mod questions;
#[cfg(test)]
mod questions_tests;
#[cfg(test)]
mod real_shape_tests;
#[cfg(test)]
mod review_fix_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod room_fix_tests;
#[cfg(test)]
mod scatter_tests;
mod searching;
mod selection;
#[cfg(test)]
mod shell_tests;
mod shortcuts;
pub(crate) mod showing;
mod slit;
#[cfg(test)]
mod slit_tests;
#[cfg(test)]
mod small_request_tests;
#[cfg(test)]
mod spline_tests;
mod status_line;
#[cfg(test)]
mod struts_tests;
#[cfg(test)]
mod symmetry_tests;
mod transform;
#[cfg(test)]
mod triangulate_tests;
#[cfg(test)]
mod updating_tests;
#[cfg(test)]
mod uv_editor_tests;
#[cfg(test)]
mod uv_hand_tests;
#[cfg(test)]
mod weighted_tests;
mod whose_keys;
pub(crate) use whose_keys::PROJECTS_PART;
mod welding_distance;
#[cfg(test)]
mod welding_distance_tests;
#[cfg(test)]
mod whose_keys_tests;

#[cfg(test)]
mod autosave_tests;
#[cfg(test)]
mod following_tests;
#[cfg(test)]
mod gathering_tests;
pub(crate) mod going_to;
#[cfg(test)]
mod going_to_tests;
#[cfg(test)]
mod gradient_tests;
#[cfg(test)]
mod heavy_check;
#[cfg(test)]
mod heavy_paint_check;
#[cfg(test)]
mod heavy_script_check;
#[cfg(test)]
mod heavy_sculpt_check;
#[cfg(test)]
mod interface_size_tests;
#[cfg(test)]
mod landing_tests;
#[cfg(test)]
mod lighting_tests;
#[cfg(test)]
mod look_wrong_tests;
#[cfg(test)]
mod material_smooth_check;
#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod number_field_tests;
#[cfg(test)]
mod object_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod paint_bake_tests;
#[cfg(test)]
mod paint_graph_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod random_action_tests;
#[cfg(test)]
mod script_commands_tests;
#[cfg(test)]
mod script_moments_tests;
#[cfg(test)]
mod script_sharing_tests;
#[cfg(test)]
mod scripting_tests;
#[cfg(test)]
mod scripts_panel_tests;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
mod settings_faults_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod shape_picker_tests;
#[cfg(test)]
mod smart_mask_tests;
#[cfg(test)]
mod stamps_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tool_menu_tests;
#[cfg(test)]
mod transform_tests;
#[cfg(test)]
mod trim_paint_tests;
#[cfg(test)]
mod true_colour_tests;
#[cfg(test)]
mod vertex_paint_tests;
#[cfg(test)]
mod window_keys_tests;
#[cfg(test)]
mod workflow_tests;
#[cfg(test)]
mod wrap_tests;
