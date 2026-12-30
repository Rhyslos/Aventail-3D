//! Command search ([decision 0126](../../../docs/decisions/0126-rework-and-first-use.md)):
//! Space opens a box at the top of the window; typing a few letters of a
//! command's name (or a word from what it does) lists the matches, best
//! first. Enter or a click runs the highlighted one, the arrow keys (and
//! Tab) move, Esc closes. Every command the app has is in it, with its key,
//! so it also teaches the keys. The keyboard stays in the box: a screen
//! reader is told how many were found and which one is lit
//! ([`crate::focus`]).

use crate::commands::CommandId;
use crate::focus::{self, InSight, Kind};
use crate::palette::Mode;
use crate::text::tr;
use egui::{Context, Key, KeyboardShortcut, Modifiers};

/// The key that opens the search (the project lead's choice).
pub(crate) const SEARCH_KEY: Key = Key::Space;

/// How many matches are listed at most.
pub(crate) const MAX_SHOWN: usize = 12;

/// The search box's accessible name.
pub(crate) const SEARCH_LABEL: &str = crate::text!("Command search box");

/// The list of what was found, for screen readers.
pub(crate) const FOUND_LABEL: &str = crate::text!("Commands found");

/// What the search has above and below what it found: its box, the line of
/// keys and the margins.
const AROUND_THE_FOUND: f32 = 76.0;

/// What a found entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchAction {
    /// A tool menu command.
    Command(CommandId),
    /// Switch to a mode.
    Mode(Mode),
    /// Make a ready-made shape or curve, or draw a curve.
    Create(crate::shape_picker::Shape),
    /// One of the menus' other entries.
    Menu(MenuAction),
    /// A script's command (decision 0305), by its place among the
    /// commands of the scripts turned on.
    Script(usize),
    /// A menu's list of settings or choices, opened as a small window.
    List(crate::workbench::menu_lists::MenuList),
    /// Display → Shading, and its Edges switch (`None`).
    Shading(Option<crate::viewport::Shading>),
    /// Display → Surface.
    Surface(crate::viewport::Surface),
    /// Cameras.
    Camera(tools::ViewKind),
    /// The viewport's grid lines (the View and Display menus).
    Grid(crate::viewport::GridDetail),
    /// One of the select tools (the Select menu).
    SelectTool(crate::selecting::SelectTool),
    /// Help → About the app.
    About,
    /// The row of a setting, by its id, in the Settings window.
    Setting(&'static str),
    /// A layout (the buttons on the right of the menu bar).
    Layout(crate::workbench::LayoutChoice),
    /// The painter's tools, brushes, layers and masks.
    Paint(crate::workbench::paint_entries::PaintEntry),
    /// A panel or a field: the keyboard goes there (decision 0375).
    GoTo(crate::workbench::going_to::GoTo),
}

/// Menu entries that aren't tool menu commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuAction {
    New,
    Open,
    Save,
    SaveAs,
    Import,
    Export,
    CheckForBaking,
    /// "Why does this look wrong?" (decision 0203).
    LookWrong,
    Settings,
    Keys,
    Manual,
    Glossary,
    /// Help → Report a problem… (decision 0368).
    ReportProblem,
    /// The keyboard into the bar that stays (decision 0368).
    GoToMessage,
    /// The tool in use, by its numbers (decision 0374).
    DoIt,
    /// The keyboard into the tool's first number.
    TypeAmount,
    Undo,
    Redo,
    SelectAll,
    SelectNothing,
    InvertSelection,
    SelectConnected,
    SelectSeams,
    SelectHardEdges,
    SelectFlipped,
    Hide,
    Isolate,
    ShowAll,
    UvEditor,
    ShowHardEdges,
    ShowSeams,
    ShowNormals,
    ShowCollision,
    ShowTriangles,
    HighContrast,
    /// A larger interface (Ctrl + Plus; decision 0362).
    LargerInterface,
    SmallerInterface,
    InterfaceBack,
    EditPivot,
    ApplyMirror,
    MakeLods,
    Group,
    KitSizedShapes,
    SnapToKitGrid,
    /// The selected curves make a sweep (Attributes → Makes).
    MakesSweep,
    /// The selected curves make a lathe (Attributes → Makes).
    MakesLathe,
    /// A new material graph, in the Material mode (decision 0258).
    NewMaterialGraph,
    /// The box search on the material graph's canvas.
    AddMaterialBox,
    /// A comment frame on the material graph's canvas.
    CommentFrame,
    /// Finding a box in the material graph (decision 0279).
    FindMaterialBox,
    // The rest of the menus (the December 2026 review: every entry can be
    // found).
    Bake,
    ExportAgain,
    ExportKit,
    ExportToGame,
    Quit,
    Rename,
    CopyObjects,
    PasteCopies,
    PasteInstances,
    Grow,
    Shrink,
    SimilarFacing,
    VisibleOnly,
    LockX,
    LockY,
    LockZ,
    ObjectAxes,
    Snapping,
    Symmetry,
    SmoothByAngle,
    HardByAngle,
    FixNormals,
    SplitOff,
    AddEditLayer,
    AutoUnwrap,
    SeamsFromHard,
    SuggestSeams,
    SeamLoop,
    SeamRing,
    MirrorSeams,
    SeamBrush,
    PreferSeams,
    NeverSeams,
    ClearPreference,
    SetDensity,
    MatchDensity,
    Orient,
    LatticeWarp,
    LockPieces,
    UnlockPieces,
    MakeLightmap,
    ResetView,
    FrameAll,
    ResetLayout,
    FourViews,
    Cavity,
    SoftCorners,
    BakeSeams,
    PlayerView,
    EditLayersPanel,
    LevelsPanel,
    ScriptsPanel,
    RunScript,
    StopScript,
    InstallScript,
    ScriptManager,
    HeavyShape,
    SnapTo,
    Align,
    FlatFromDice,
    ExpandAll,
    CollapseAll,
    FrameGraph,
    FrameBoxes,
    Minimap,
    /// The Material page's own windows.
    StarterGraphs,
    GraphLibrary,
}

/// The command search's entry finding a box in the material graph.
pub(crate) const FIND_MATERIAL_BOX_LABEL: &str = crate::text!("Find a box in the graph…");

impl MenuAction {
    pub(crate) const ALL: [MenuAction; 117] = [
        Self::New,
        Self::Open,
        Self::Save,
        Self::SaveAs,
        Self::Import,
        Self::Export,
        Self::CheckForBaking,
        Self::LookWrong,
        Self::Settings,
        Self::Keys,
        Self::Manual,
        Self::Glossary,
        Self::ReportProblem,
        Self::GoToMessage,
        Self::DoIt,
        Self::TypeAmount,
        Self::Undo,
        Self::Redo,
        Self::SelectAll,
        Self::SelectNothing,
        Self::InvertSelection,
        Self::SelectConnected,
        Self::SelectSeams,
        Self::SelectHardEdges,
        Self::SelectFlipped,
        Self::Hide,
        Self::Isolate,
        Self::ShowAll,
        Self::UvEditor,
        Self::ShowHardEdges,
        Self::ShowSeams,
        Self::ShowNormals,
        Self::ShowCollision,
        Self::ShowTriangles,
        Self::HighContrast,
        Self::LargerInterface,
        Self::SmallerInterface,
        Self::InterfaceBack,
        Self::EditPivot,
        Self::ApplyMirror,
        Self::MakeLods,
        Self::Group,
        Self::KitSizedShapes,
        Self::SnapToKitGrid,
        Self::MakesSweep,
        Self::MakesLathe,
        Self::NewMaterialGraph,
        Self::AddMaterialBox,
        Self::CommentFrame,
        Self::FindMaterialBox,
        Self::Bake,
        Self::ExportAgain,
        Self::ExportKit,
        Self::ExportToGame,
        Self::Quit,
        Self::Rename,
        Self::CopyObjects,
        Self::PasteCopies,
        Self::PasteInstances,
        Self::Grow,
        Self::Shrink,
        Self::SimilarFacing,
        Self::VisibleOnly,
        Self::LockX,
        Self::LockY,
        Self::LockZ,
        Self::ObjectAxes,
        Self::Snapping,
        Self::Symmetry,
        Self::SmoothByAngle,
        Self::HardByAngle,
        Self::FixNormals,
        Self::SplitOff,
        Self::AddEditLayer,
        Self::AutoUnwrap,
        Self::SeamsFromHard,
        Self::SuggestSeams,
        Self::SeamLoop,
        Self::SeamRing,
        Self::MirrorSeams,
        Self::SeamBrush,
        Self::PreferSeams,
        Self::NeverSeams,
        Self::ClearPreference,
        Self::SetDensity,
        Self::MatchDensity,
        Self::Orient,
        Self::LatticeWarp,
        Self::LockPieces,
        Self::UnlockPieces,
        Self::MakeLightmap,
        Self::ResetView,
        Self::FrameAll,
        Self::ResetLayout,
        Self::FourViews,
        Self::Cavity,
        Self::SoftCorners,
        Self::BakeSeams,
        Self::PlayerView,
        Self::EditLayersPanel,
        Self::LevelsPanel,
        Self::ScriptsPanel,
        Self::RunScript,
        Self::StopScript,
        Self::InstallScript,
        Self::ScriptManager,
        Self::HeavyShape,
        Self::SnapTo,
        Self::Align,
        Self::FlatFromDice,
        Self::ExpandAll,
        Self::CollapseAll,
        Self::FrameGraph,
        Self::FrameBoxes,
        Self::Minimap,
        Self::StarterGraphs,
        Self::GraphLibrary,
    ];

    /// Its name, where it lives, and what it does.
    pub(crate) fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::New => (tr("New"), tr("File"), tr("Start a new, empty project")),
            Self::Open => (tr("Open…"), tr("File"), tr("Open a saved project")),
            Self::Save => (tr("Save"), tr("File"), tr("Save the project")),
            Self::SaveAs => (
                tr("Save As…"),
                tr("File"),
                tr("Save the project under a new name or in another folder"),
            ),
            Self::Import => (
                tr("Import…"),
                tr("File"),
                tr("Bring in a model from an OBJ file"),
            ),
            Self::Export => (
                tr("Export…"),
                tr("File"),
                tr("Save the model for a game engine or a texturing program (glTF or OBJ)"),
            ),
            Self::CheckForBaking => (
                tr("Check for baking…"),
                tr("UV"),
                tr("List what would spoil a bake: overlapping pieces, missing UVs and more"),
            ),
            Self::LookWrong => (
                tr("Why does this look wrong?"),
                tr("Paint layers"),
                tr(
                    "Find what makes a painted model look off: seams, stretched or too few pixels, \
                    flat lighting",
                ),
            ),
            Self::Settings => (
                tr("Settings…"),
                tr("Edit"),
                tr("Every preference in one place: look, units, navigation, undo"),
            ),
            Self::Keys => (
                tr("Keys"),
                tr("Menu bar"),
                tr("See every key on a drawn keyboard"),
            ),
            Self::Manual => (
                tr("User manual"),
                tr("Help"),
                tr("Open the user manual in your web browser"),
            ),
            Self::Glossary => (
                tr("Words used in the app"),
                tr("Help"),
                tr("What points, pieces, seams, pivots and the rest mean (glossary)"),
            ),
            Self::ReportProblem => (
                tr(crate::workbench::REPORT_ENTRY),
                tr("Help"),
                tr(crate::workbench::REPORT_HELP),
            ),
            Self::GoToMessage => (
                tr("Go to the message at the top"),
                tr("Command search"),
                tr(
                    "With the keyboard, to the buttons of a message that stays: a save that failed, a damaged project",
                ),
            ),
            Self::DoIt => (
                tr(crate::attributes::amounts::DO_IT),
                tr("Tool in use"),
                tr("What the tool in use is set to, by its numbers in Attributes, without a drag"),
            ),
            Self::TypeAmount => (
                tr("Type the tool's amount"),
                tr("Tool in use"),
                tr("The keyboard into the first number of the tool in use, in Attributes"),
            ),
            Self::Undo => (tr("Undo"), tr("Edit"), tr("Take back the last step")),
            Self::Redo => (tr("Redo"), tr("Edit"), tr("Do again what was taken back")),
            Self::SelectAll => (tr("Select all"), tr("Select"), tr("Select everything")),
            Self::SelectNothing => (tr("Deselect"), tr("Select"), tr("Clear the selection")),
            Self::InvertSelection => (
                tr("Invert the selection"),
                tr("Select"),
                tr("Select what isn't selected, and unselect what is"),
            ),
            Self::SelectConnected => (
                tr("Select connected"),
                tr("Select"),
                tr("The whole part the selection is on"),
            ),
            Self::SelectSeams => (
                tr("Select seams"),
                tr("Select"),
                tr("Every seam of the shapes"),
            ),
            Self::SelectHardEdges => (
                tr("Select hard edges"),
                tr("Select"),
                tr("Every hard edge of the shapes"),
            ),
            Self::SelectFlipped => (
                tr("Select flipped"),
                tr("Select"),
                tr("The polygons facing the wrong way"),
            ),
            Self::Hide => (
                tr("Hide the selection"),
                tr("View → Show and hide"),
                tr("Hide what is selected"),
            ),
            Self::Isolate => (
                tr("Isolate the selection"),
                tr("View → Show and hide"),
                tr("Hide everything except what is selected"),
            ),
            Self::ShowAll => (
                tr("Show everything"),
                tr("View → Show and hide"),
                tr("Show everything hidden"),
            ),
            Self::UvEditor => (
                tr("UV Editor"),
                tr("Window"),
                tr("Show the UV Editor beside the viewport, or put it away"),
            ),
            Self::ShowHardEdges => (
                tr("Show hard edges"),
                tr("Display"),
                tr("Mark hard edges while editing points, edges or polygons"),
            ),
            Self::ShowSeams => (
                tr("Show seams"),
                tr("Display"),
                tr("Mark seams while editing points, edges or polygons"),
            ),
            Self::ShowNormals => (
                tr("Show normals"),
                tr("Display"),
                tr("Show which way each polygon faces, as short lines"),
            ),
            Self::ShowCollision => (
                tr("Show collision"),
                tr("Display"),
                tr("Outline every object's collision shapes, not only the selected objects'"),
            ),
            Self::ShowTriangles => (
                tr(crate::viewport::chrome::TRIANGLES_ENTRY),
                tr("Display"),
                tr("Draw faint lines where the export cuts polygons into triangles"),
            ),
            Self::HighContrast => (
                tr("High contrast"),
                tr("Settings"),
                tr("Draw the selection larger, with a dark rim"),
            ),
            Self::LargerInterface => (
                tr(crate::interface_size::LARGER_NAME),
                tr("Settings"),
                tr("Text, buttons and panels one step larger"),
            ),
            Self::SmallerInterface => (
                tr(crate::interface_size::SMALLER_NAME),
                tr("Settings"),
                tr("Text, buttons and panels one step smaller"),
            ),
            Self::InterfaceBack => (
                tr(crate::interface_size::BACK_NAME),
                tr("Settings"),
                tr("Text, buttons and panels at their standard size"),
            ),
            Self::EditPivot => (
                tr("Edit pivot"),
                tr("Tools"),
                tr("Move and turn the selected objects' pivots, not their shapes"),
            ),
            Self::ApplyMirror => (
                tr("Apply mirror"),
                tr("Mesh → Shape and object"),
                tr(
                    "Make the mirrored half of a symmetrical object part of its shape (symmetry off)",
                ),
            ),
            Self::MakeLods => (
                tr("Make levels of detail"),
                tr("Attributes"),
                tr(
                    "Give the selected shapes simpler copies for a game to draw far away; their \
                     settings are in the Levels panel (Window → Levels)",
                ),
            ),
            Self::Group => (
                tr("Group"),
                tr("Create"),
                tr("An empty object to hold and organise other objects"),
            ),
            Self::KitSizedShapes => (
                tr(crate::kit::KIT_SIZED_LABEL),
                tr("Create → Modular kit"),
                tr(crate::kit::KIT_SIZED_HELP),
            ),
            Self::SnapToKitGrid => (
                tr(crate::kit::KIT_SNAP_LABEL),
                tr("Create → Modular kit"),
                tr(crate::kit::KIT_SNAP_HELP),
            ),
            Self::MakesSweep => (
                tr("Sweep the curve"),
                tr("Attributes → Makes"),
                tr(
                    "Make the selected curves sweeps: a cross-section carried along each, for \
                     pipes, cables and rails",
                ),
            ),
            Self::MakesLathe => (
                tr("Lathe the curve"),
                tr("Attributes → Makes"),
                tr(
                    "Make the selected curves lathes: each spun round an axis, for vases, \
                     bottles and wheels",
                ),
            ),
            Self::NewMaterialGraph => (
                tr("New material graph"),
                tr("Material"),
                tr("Start a material graph: boxes joined by wires that make a seamless material"),
            ),
            Self::AddMaterialBox => (
                tr("Add a box"),
                tr("Material"),
                tr("Find a box to add to the material graph (Space on the canvas)"),
            ),
            Self::CommentFrame => (
                tr("Comment frame"),
                tr("Material"),
                tr("A coloured frame with a title round the selected boxes, to group them"),
            ),
            Self::Bake => (
                tr(crate::workbench::BAKER_ENTRY),
                tr("File"),
                tr(
                    "Bake normal, occlusion, curvature and other maps onto the selected object's UVs as picture files",
                ),
            ),
            Self::ExportAgain => (
                tr("Export again"),
                tr("File"),
                tr("Repeat the last export, the same way to the same file"),
            ),
            Self::ExportKit => (
                tr("Export kit…"),
                tr("File"),
                tr(
                    "Export each selected object as a file of its own: modular pieces for a game engine",
                ),
            ),
            Self::ExportToGame => (
                tr("Export to game project"),
                tr("File"),
                tr("Export straight into the game project folder chosen in the Export window"),
            ),
            Self::Quit => (tr("Quit"), tr("File"), tr("Close the app")),
            Self::Rename => (
                tr("Rename"),
                tr("Edit"),
                tr("Give the selected object another name"),
            ),
            Self::CopyObjects => (
                tr("Copy objects"),
                tr("Edit"),
                tr("Copy the selected objects, to paste as copies or instances"),
            ),
            Self::PasteCopies => (
                tr("Paste copies"),
                tr("Edit"),
                tr("Paste copies of the copied objects"),
            ),
            Self::PasteInstances => (
                tr("Paste instances"),
                tr("Edit"),
                tr("Paste instances of the copied objects: they follow their original"),
            ),
            Self::Grow => (
                tr("Grow selection"),
                tr("Select"),
                tr("Add every element touching the selection"),
            ),
            Self::Shrink => (
                tr("Shrink selection"),
                tr("Select"),
                tr("Take away the selection's outer rim"),
            ),
            Self::SimilarFacing => (
                tr("Select same facing"),
                tr("Select"),
                tr("Add every polygon facing within 30° of a selected polygon"),
            ),
            Self::VisibleOnly => (
                tr("Select only visible"),
                tr("Select"),
                tr(
                    "Boxes, lassos and the paint select leave out what is behind the shape: on or off",
                ),
            ),
            Self::LockX => (
                tr("Lock X"),
                tr("Tools"),
                tr("Keep X as it is while moving, rotating or scaling: on or off"),
            ),
            Self::LockY => (
                tr("Lock Y"),
                tr("Tools"),
                tr("Keep Y as it is while moving, rotating or scaling: on or off"),
            ),
            Self::LockZ => (
                tr("Lock Z"),
                tr("Tools"),
                tr("Keep Z as it is while moving, rotating or scaling: on or off"),
            ),
            Self::ObjectAxes => (
                tr("Object axes"),
                tr("Tools"),
                tr("The gizmo follows the object's own axes, or the world's"),
            ),
            Self::Snapping => (
                tr("Snapping"),
                tr("Tools"),
                tr("Snap moves to points, edges, polygons and the grid: on or off"),
            ),
            Self::Symmetry => (
                tr("Symmetry"),
                tr("Tools"),
                tr("Make every edit on the other side of the selected objects too: on or off"),
            ),
            Self::SmoothByAngle => (
                tr(crate::viewport::chrome::AUTO_HARD_EDGES_ENTRY),
                tr("Mesh → Shading"),
                tr("Shade the selected objects by angle: sharp edges crisp, the rest smooth"),
            ),
            Self::HardByAngle => (
                tr("Hard edges by angle"),
                tr("Mesh → Shading"),
                tr("Mark every edge sharper than an angle hard, and the rest soft"),
            ),
            Self::FixNormals => (
                tr("Fix normals"),
                tr("Mesh → Shading"),
                tr("Turn every polygon that faces the wrong way round"),
            ),
            Self::SplitOff => (
                tr("Split off"),
                tr("Mesh → Shape and object"),
                tr("Move the selected polygons into a new object of their own"),
            ),
            Self::AddEditLayer => (
                tr(crate::layers::ADD_LAYER_LABEL),
                tr("Mesh → Shape and object"),
                tr("Keep the next edits in a layer of their own, to switch off or delete together"),
            ),
            Self::AutoUnwrap => (
                tr(crate::workbench::RUN_AUTO_UNWRAP),
                tr("UV → Auto-unwrap"),
                tr("Seams, unwrap, texel density and packing for the selected objects in one go"),
            ),
            Self::SeamsFromHard => (
                tr(crate::workbench::SEAMS_FROM_HARD_LABEL),
                tr("UV → Seams"),
                tr("Mark every hard edge of the selected objects as a seam"),
            ),
            Self::SuggestSeams => (
                tr(crate::workbench::SUGGEST_SEAMS_LABEL),
                tr("UV → Seams"),
                tr("Replace the selected objects' seams with suggested ones"),
            ),
            Self::SeamLoop => (
                tr(crate::workbench::SEAM_LOOP_LABEL),
                tr("UV → Seams"),
                tr("Mark the edge loop through each selected edge as a seam"),
            ),
            Self::SeamRing => (
                tr(crate::workbench::SEAM_RING_LABEL),
                tr("UV → Seams"),
                tr("Mark the edge ring through each selected edge as seams"),
            ),
            Self::MirrorSeams => (
                tr(crate::workbench::MIRROR_SEAMS_LABEL),
                tr("UV → Seams"),
                tr("Mark the same seams on the other side of the shape"),
            ),
            Self::SeamBrush => (
                tr(crate::workbench::SEAM_BRUSH_LABEL),
                tr("UV → Seams"),
                tr("Drag over edges to mark them as seams: on or off"),
            ),
            Self::PreferSeams => (
                tr(crate::workbench::PREFER_LABEL),
                tr("UV → Seams"),
                tr("Suggested seams go along the selected edges when they can"),
            ),
            Self::NeverSeams => (
                tr(crate::workbench::NEVER_LABEL),
                tr("UV → Seams"),
                tr("Suggested seams stay off the selected edges"),
            ),
            Self::ClearPreference => (
                tr(crate::workbench::CLEAR_PREFERENCE_LABEL),
                tr("UV → Seams"),
                tr("Let suggested seams go along the selected edges or not, as suits"),
            ),
            Self::SetDensity => (
                tr(crate::workbench::SET_DENSITY_LABEL),
                tr("UV → Lay out"),
                tr("Scale the selected pieces to the project's texel density"),
            ),
            Self::MatchDensity => (
                tr(crate::workbench::MATCH_DENSITY_LABEL),
                tr("UV → Lay out"),
                tr("Scale the selected pieces to the same texel density as each other"),
            ),
            Self::Orient => (
                tr(crate::workbench::ORIENT_LABEL),
                tr("UV → Pieces"),
                tr("Turn the piece so the selected edge lies level or upright"),
            ),
            Self::LatticeWarp => (
                tr(crate::workbench::UV_LATTICE_LABEL),
                tr("UV → Pieces"),
                tr("Bend the selected UVs with a grid of handles: on or off"),
            ),
            Self::LockPieces => (
                tr(crate::workbench::LOCK_LABEL),
                tr("UV → Pieces"),
                tr("No automatic tool changes the selected pieces"),
            ),
            Self::UnlockPieces => (
                tr(crate::workbench::UNLOCK_LABEL),
                tr("UV → Pieces"),
                tr("The automatic tools may change the selected pieces again"),
            ),
            Self::MakeLightmap => (
                tr(crate::workbench::MAKE_LIGHTMAP_LABEL),
                tr("UV → Lightmap UVs"),
                tr("Give the selected objects a second UV set for baked light"),
            ),
            Self::ResetView => (
                tr("Reset view"),
                tr("View"),
                tr("Go back to the opening camera view"),
            ),
            Self::FrameAll => (
                tr("Frame all"),
                tr("View"),
                tr("Fit everything in the view"),
            ),
            Self::ResetLayout => (
                tr("Reset panel layout"),
                tr("View"),
                tr("Put this layout's panels back where they were at first"),
            ),
            Self::FourViews => (
                tr(crate::viewport::chrome::FOUR_VIEWS_ENTRY),
                tr("Panel"),
                tr("Show the perspective, top, front and right views at once, or only one"),
            ),
            Self::Cavity => (
                tr(crate::viewport::chrome::CAVITY_ENTRY),
                tr("Display"),
                tr("Brighten ridges and darken creases, so the form reads: on or off"),
            ),
            Self::SoftCorners => (
                tr(crate::viewport::chrome::SOFT_CORNERS_ENTRY),
                tr("Display"),
                tr("Darken surfaces a little where they meet: on or off"),
            ),
            Self::BakeSeams => (
                tr(crate::viewport::chrome::BAKE_SEAMS_ENTRY),
                tr("Display"),
                tr("See where a normal map will show its seams: on or off"),
            ),
            Self::PlayerView => (
                tr(crate::viewport::look::PLAYER_ENTRY),
                tr("Display"),
                tr("Show the model as small as a player sees it in the game: on or off"),
            ),
            Self::EditLayersPanel => (
                tr(crate::workbench::EDIT_LAYERS_ENTRY),
                tr("Window"),
                tr("Show the Edit layers panel, or put it away"),
            ),
            Self::LevelsPanel => (
                tr(crate::workbench::LEVELS_ENTRY),
                tr("Window"),
                tr("Show the Levels panel, or put it away"),
            ),
            Self::ScriptsPanel => (
                tr("Scripts panel"),
                tr("Scripts"),
                tr("Show the Scripts panel, or put it away"),
            ),
            Self::RunScript => (
                tr(crate::workbench::RUN_FILE_ENTRY),
                tr("Scripts"),
                tr("Run a LustScript or Lua file on this project"),
            ),
            Self::StopScript => (
                tr("Stop the script"),
                tr("Scripts"),
                tr("Stop the script that's running"),
            ),
            Self::InstallScript => (
                tr(crate::workbench::INSTALL_ENTRY),
                tr("Scripts"),
                tr("Add a script someone gave you to your library"),
            ),
            Self::ScriptManager => (
                tr(crate::workbench::MANAGER_ENTRY),
                tr("Scripts"),
                tr("Your scripts: what each does, its keys and its place on the palette"),
            ),
            Self::HeavyShape => (
                tr("Add a heavy test shape"),
                tr("Help → Developer"),
                tr("Adds a bumpy ball of 3 million polygons, to see how your computer copes"),
            ),
            Self::SnapTo => (
                tr(crate::workbench::SNAP_TO_LABEL),
                tr("Tools"),
                tr("Move the selected objects onto the object you click next"),
            ),
            Self::Align => (
                tr(crate::workbench::ALIGN_OBJECTS_LABEL),
                tr("Tools"),
                tr("Line the selected objects up with the object you click next"),
            ),
            Self::FlatFromDice => (
                tr(crate::viewport::chrome::FLAT_FROM_DICE_ENTRY),
                tr("Display"),
                tr("Clicking the view dice also makes the view flat: on or off"),
            ),
            Self::ExpandAll => (
                tr("Expand all"),
                tr("Objects → View"),
                tr("Unfold every group in the Objects panel"),
            ),
            Self::CollapseAll => (
                tr("Collapse all"),
                tr("Objects → View"),
                tr("Fold every group in the Objects panel"),
            ),
            Self::FrameGraph => (
                tr(crate::material::minimap::FRAME_ALL_LABEL),
                tr("Material graph → View"),
                tr("Fit every box of the material graph on its canvas"),
            ),
            Self::FrameBoxes => (
                tr(crate::material::minimap::FRAME_SELECTED_LABEL),
                tr("Material graph → View"),
                tr("Fit the selected boxes of the material graph on its canvas"),
            ),
            Self::Minimap => (
                tr(crate::material::minimap::MINIMAP_LABEL),
                tr("Material graph → View"),
                tr("A small map of the whole graph in the canvas's corner: on or off"),
            ),
            Self::StarterGraphs => (
                tr(crate::material::starters::STARTERS_LABEL),
                tr("Material graph"),
                tr(
                    "Open a copy of a ready-made material (bricks, stone, wood…), explained step by step",
                ),
            ),
            Self::GraphLibrary => (
                tr(crate::material::library::LIBRARY_LABEL),
                tr("Material graph"),
                tr("Every graph and own box, of this project and your library, with pictures"),
            ),
            Self::FindMaterialBox => (
                tr(FIND_MATERIAL_BOX_LABEL),
                tr("Material"),
                tr(
                    "Find a box or a comment frame in the material graph by its name, and go \
                     to it (the search field on the canvas bar)",
                ),
            ),
        }
    }

    /// Other words for it, or for what it does, that people search for.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::New => tr("tab project scene start"),
            Self::Open => tr("load tab"),
            Self::SelectNothing => tr("select nothing none clear"),
            Self::InvertSelection => tr("other"),
            Self::Undo => tr("back"),
            Self::DoIt => tr("apply confirm carry out"),
            Self::TypeAmount => tr("number distance width depth position keyboard field"),
            Self::ShowHardEdges => tr("sharp smoothing"),
            Self::Settings => tr(
                "all settings preferences options layouts tabs autosave backup language keyboard",
            ),
            Self::LargerInterface => tr("interface size text bigger zoom scale magnify readable"),
            Self::SmallerInterface => tr("interface size text zoom scale"),
            Self::InterfaceBack => tr("interface size text zoom scale reset standard"),
            Self::MakeLods => tr("lod lods"),
            Self::Bake => tr("bake maps high detail"),
            Self::ExportKit => tr("modular"),
            Self::ExportToGame => tr("godot unity unreal engine"),
            Self::Quit => tr("exit"),
            Self::Grow => tr("bigger expand"),
            Self::Shrink => tr("smaller"),
            Self::SimilarFacing => tr("direction"),
            Self::VisibleOnly => tr("see through hidden"),
            Self::LockX => tr("axis"),
            Self::LockY => tr("axis"),
            Self::LockZ => tr("axis"),
            Self::ObjectAxes => tr("local global"),
            Self::Snapping => tr("snap magnet"),
            Self::Symmetry => tr("mirror"),
            Self::SmoothByAngle => tr("automatic hard edges auto smooth smoothing"),
            Self::HardByAngle => tr("smoothing"),
            Self::FixNormals => tr("flipped inside out recalculate"),
            Self::SplitOff => tr("separate detach"),
            Self::AutoUnwrap => tr("automatic unwrap everything"),
            Self::SuggestSeams => tr("automatic"),
            Self::NeverSeams => tr("protect avoid"),
            Self::ClearPreference => tr("free"),
            Self::SetDensity => tr("pixels per metre resolution"),
            Self::MatchDensity => tr("pixels per metre resolution even"),
            Self::Orient => tr("straight rotate"),
            Self::LockPieces => tr("protect freeze"),
            Self::UnlockPieces => tr("free"),
            Self::MakeLightmap => tr("light map baking godot"),
            Self::ResetView => tr("camera home"),
            Self::FrameAll => tr("zoom fit"),
            Self::ResetLayout => tr("panels windows dock default"),
            Self::FourViews => tr("quad split"),
            Self::Cavity => tr("curvature"),
            Self::SoftCorners => tr("ambient occlusion ao"),
            Self::PlayerView => tr("distance size"),
            Self::LevelsPanel => tr("lod levels of detail"),
            Self::ScriptsPanel => tr("code editor console output"),
            Self::RunScript => tr("code"),
            Self::StopScript => tr("cancel"),
            Self::InstallScript => tr("plugin addon"),
            Self::ScriptManager => tr("plugins addons"),
            Self::HeavyShape => tr("stress performance"),
            Self::SnapTo => tr("place onto surface"),
            Self::Align => tr("line up distribute"),
            _ => "",
        }
    }

    /// Its key, if it has one.
    pub(crate) fn shortcut(self) -> Option<KeyboardShortcut> {
        use crate::workbench::showing;
        Some(match self {
            Self::New => crate::project::NEW_SHORTCUT,
            Self::Open => crate::project::OPEN_SHORTCUT,
            Self::Save => crate::project::SAVE_SHORTCUT,
            Self::SaveAs => crate::project::SAVE_AS_SHORTCUT,
            Self::Settings => crate::settings::SETTINGS_SHORTCUT,
            Self::LargerInterface => crate::interface_size::LARGER,
            Self::SmallerInterface => crate::interface_size::SMALLER,
            Self::InterfaceBack => crate::interface_size::BACK,
            Self::Undo => crate::objects::UNDO_SHORTCUT,
            Self::Redo => crate::objects::REDO_SHORTCUT,
            Self::SelectAll => crate::selecting::SELECT_ALL_SHORTCUT,
            Self::SelectNothing => crate::objects::DESELECT_SHORTCUT,
            Self::InvertSelection => crate::selecting::INVERT_SHORTCUT,
            Self::SelectConnected => crate::selecting::CONNECTED_SHORTCUT,
            Self::Hide => showing::HIDE_KEYS,
            Self::Isolate => showing::ISOLATE_KEYS,
            Self::ShowAll => showing::SHOW_ALL_KEYS,
            Self::CopyObjects => crate::workbench::COPY_KEYS,
            Self::PasteCopies => crate::workbench::PASTE_KEYS,
            Self::PasteInstances => crate::workbench::PASTE_INSTANCES_KEYS,
            Self::LockX | Self::LockY | Self::LockZ => {
                let axis = match self {
                    Self::LockX => 0,
                    Self::LockY => 1,
                    _ => 2,
                };
                crate::transforming::LOCK_KEYS[axis].0
            }
            Self::ObjectAxes => {
                KeyboardShortcut::new(Modifiers::NONE, crate::transforming::AXES_KEY)
            }
            Self::FrameAll => {
                KeyboardShortcut::new(Modifiers::NONE, crate::viewport::Frame::All.key())
            }
            Self::FourViews => {
                KeyboardShortcut::new(Modifiers::NONE, crate::viewport::FOUR_VIEWS_KEY)
            }
            Self::ScriptsPanel => crate::workbench::SCRIPTS_PANEL_KEY,
            Self::AddMaterialBox => {
                KeyboardShortcut::new(Modifiers::NONE, crate::material::BOX_SEARCH_KEY)
            }
            Self::CommentFrame => {
                KeyboardShortcut::new(Modifiers::NONE, crate::material::COMMENT_KEY)
            }
            _ => return None,
        })
    }
}

/// One entry the search can find.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SearchEntry {
    /// Its name.
    pub(crate) name: String,
    /// Where it lives, such as "Mesh" or "File".
    pub(crate) place: String,
    /// What it does.
    pub(crate) help: String,
    /// Other words it is found by, never shown.
    pub(crate) words: String,
    /// Its key, as shown.
    pub(crate) keys: Option<String>,
    /// Why it can't be used now, if it can't.
    pub(crate) not_now: Option<String>,
    pub(crate) action: SearchAction,
}

/// How well `entry` matches `query` (lower is better), or `None` for no
/// match. Every word of the query must appear in the name or the help; a
/// name starting with the query beats a word of the name starting with
/// it, which beats a match only in the help, the place or its other words.
pub(crate) fn score(entry: &SearchEntry, query: &str) -> Option<u32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(10);
    }
    let name = entry.name.to_lowercase();
    // A setting is found by its name and its words: its explanation mentions
    // tools, and would put it among them.
    let help = match entry.action {
        SearchAction::Setting(_) => String::new(),
        _ => entry.help.to_lowercase(),
    };
    let place = entry.place.to_lowercase();
    let other = entry.words.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let everywhere =
        |w: &str| name.contains(w) || help.contains(w) || place.contains(w) || other.contains(w);
    if !words.iter().all(|w| everywhere(w)) {
        return None;
    }
    let starts_word = |text: &str, w: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|part| part.starts_with(w))
    };
    let base = if name.starts_with(&query) {
        0
    } else if words.iter().all(|w| starts_word(&name, w)) {
        1
    } else if words.iter().all(|w| name.contains(w)) {
        2
    } else if words
        .iter()
        .all(|w| starts_word(&help, w) || starts_word(&name, w) || starts_word(&other, w))
    {
        3
    } else {
        4
    };
    // Things that can't be used now sort below the rest of their kind.
    Some(base * 2 + u32::from(entry.not_now.is_some()))
}

/// The entries matching `query`, best first (ties keep their order), and
/// no more than fit.
#[cfg(test)]
pub(crate) fn matches<'a>(entries: &'a [SearchEntry], query: &str) -> Vec<&'a SearchEntry> {
    found(entries, query).0
}

/// The best [`MAX_SHOWN`] entries matching `query`, and how many match.
pub(crate) fn found<'a>(entries: &'a [SearchEntry], query: &str) -> (Vec<&'a SearchEntry>, usize) {
    let mut found: Vec<(u32, usize, &SearchEntry)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| score(e, query).map(|s| (s, i, e)))
        .collect();
    found.sort_by_key(|(s, i, _)| (*s, *i));
    let all = found.len();
    let best = found.into_iter().map(|(_, _, e)| e).take(MAX_SHOWN);
    (best.collect(), all)
}

/// How many were found, `all` in all of which `shown` are listed, in words
/// for a screen reader.
pub(crate) fn count_words(shown: usize, all: usize) -> String {
    if all > shown {
        crate::trf!("{} found, the best {} listed", all, shown)
    } else {
        crate::trf!("{} found", all)
    }
}

/// The search while open.
#[derive(Debug, Clone, Default)]
pub(crate) struct CommandSearch {
    pub(crate) open: bool,
    pub(crate) query: String,
    pub(crate) highlight: usize,
    /// The text box takes the keyboard the first frame it shows.
    focus_pending: bool,
    /// Whether the fields in sight have been asked for their names.
    pub(crate) fields_read: bool,
}

impl CommandSearch {
    pub(crate) fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.highlight = 0;
        self.focus_pending = true;
        self.fields_read = false;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.query.clear();
    }

    /// Draws the search, if open, and returns the action chosen.
    pub(crate) fn show(&mut self, ctx: &Context, entries: &[SearchEntry]) -> Option<SearchAction> {
        if !self.open {
            return None;
        }
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if escape {
            self.close();
            return None;
        }
        let (found, all) = found(entries, &self.query);
        if down && self.highlight + 1 < found.len() {
            self.highlight += 1;
        }
        if up {
            self.highlight = self.highlight.saturating_sub(1);
        }
        self.highlight = self.highlight.min(found.len().saturating_sub(1));
        let mut chosen = None;
        if enter {
            chosen = found.get(self.highlight).map(|e| e.action);
        }
        let moved = up || down;
        let screen = ctx.content_rect();
        let width = 460.0_f32.min(screen.width() - 32.0);
        // Down to the window's foot, with the line of keys always in sight:
        // what is found scrolls.
        let top = screen.top() + 72.0_f32.min(screen.height() * 0.15);
        let room = (screen.bottom() - top - AROUND_THE_FOUND).max(60.0);
        egui::Area::new(egui::Id::new("command search"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(screen.center().x - width / 2.0, top))
            .show(ctx, |ui| {
                focus::keep(ui, Kind::List);
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    // (A new overlay starts out 400 points tall at most.)
                    ui.set_max_height(room + AROUND_THE_FOUND);
                    let edit = egui::TextEdit::singleline(&mut self.query)
                        .hint_text(tr("Type a command, such as extrude or export"))
                        .desired_width(f32::INFINITY);
                    let response = ui.add(edit);
                    // Its name is for screen readers (and tests) only.
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::TextEdit,
                            true,
                            tr(SEARCH_LABEL),
                        )
                    });
                    if self.focus_pending {
                        response.request_focus();
                        self.focus_pending = false;
                    }
                    if response.changed() {
                        self.highlight = 0;
                    }
                    ui.add_space(4.0);
                    focus::tell_count(ui, "commands", &count_words(found.len(), all));
                    if found.is_empty() {
                        ui.label(
                            egui::RichText::new(tr("Nothing found. Try another word."))
                                .color(crate::theme::TEXT_WEAK),
                        );
                    }
                    egui::ScrollArea::vertical()
                        .max_height(room)
                        .show_in_sight(ui, |ui| {
                            focus::tell_list(ui, tr(FOUND_LABEL), None);
                            for (i, entry) in found.iter().enumerate() {
                                let row = show_found(ui, entry, i == self.highlight);
                                focus::tell_row(
                                    &row,
                                    i,
                                    found.len(),
                                    i == self.highlight,
                                    Some(response.id),
                                );
                                if row.clicked() {
                                    chosen = Some(entry.action);
                                }
                                let about = ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {}",
                                        entry.place, entry.help
                                    ))
                                    .small()
                                    .color(crate::theme::TEXT_WEAK),
                                );
                                if moved && i == self.highlight {
                                    ui.scroll_to_rect(row.rect.union(about.rect), None);
                                }
                            }
                        });
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(tr("↑ ↓ choose · Enter run · Esc close"))
                            .small()
                            .color(crate::theme::TEXT_WEAK),
                    );
                });
            });
        if chosen.is_some() {
            self.close();
        }
        chosen
    }
}

/// One found entry's row, `lit` or not, with what it does when pointed at.
fn show_found(ui: &mut egui::Ui, entry: &SearchEntry, lit: bool) -> egui::Response {
    let text = match &entry.keys {
        Some(keys) => crate::trf!("{}    {}", entry.name, keys),
        None => entry.name.clone(),
    };
    let hint = match &entry.not_now {
        Some(why) => crate::trf!(
            "{} › {}\n{}\nNot now: {}",
            entry.place,
            entry.name,
            entry.help,
            why
        ),
        None => format!("{} › {}\n{}", entry.place, entry.name, entry.help),
    };
    let mut label = egui::RichText::new(text);
    if entry.not_now.is_some() {
        label = label.color(crate::theme::TEXT_WEAK);
    }
    let row = ui.add(egui::Button::selectable(lit, label));
    // Why it can't be used, and what it does: read after its name.
    let about = match &entry.not_now {
        Some(why) => crate::trf!("{}. Not now: {}", entry.help, why),
        None => entry.help.clone(),
    };
    focus::tell_about(&row, about);
    row.on_hover_text(hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, help: &str) -> SearchEntry {
        SearchEntry {
            name: name.into(),
            place: "Mesh".into(),
            help: help.into(),
            words: String::new(),
            keys: None,
            not_now: None,
            action: SearchAction::Menu(MenuAction::Save),
        }
    }

    #[test]
    fn names_starting_with_the_query_come_first() {
        let entries = vec![
            entry("Inset", "Shrink the polygons inward, making a border"),
            entry("Extrude", "Pull the selected polygons out"),
            entry("Export…", "Save the model for a game engine"),
        ];
        let found: Vec<&str> = matches(&entries, "ex")
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(found, ["Extrude", "Export…"]);
        // A word in the help finds it too, after the names.
        let found: Vec<&str> = matches(&entries, "border")
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(found, ["Inset"]);
        // Case and spaces don't matter; every word must be there.
        assert_eq!(matches(&entries, "  EXTRUDE ").len(), 1);
        assert_eq!(matches(&entries, "pull polygons").len(), 1);
        assert!(matches(&entries, "pull nothing").is_empty());
    }

    #[test]
    fn what_cant_be_used_now_comes_after_what_can() {
        let mut busy = entry("Bevel", "Cut the corner off edges");
        busy.not_now = Some("Select edges first".into());
        let entries = vec![busy, entry("Bevel copy", "Cut the corner off")];
        let found = matches(&entries, "bevel");
        assert_eq!(found[0].name, "Bevel copy");
    }

    #[test]
    fn an_empty_query_lists_the_first_ones_and_never_too_many() {
        let entries: Vec<SearchEntry> = (0..40).map(|i| entry(&format!("C{i}"), "x")).collect();
        assert_eq!(matches(&entries, "").len(), MAX_SHOWN);
        assert_eq!(matches(&entries, "")[0].name, "C0");
    }

    #[test]
    fn every_menu_action_reads_well() {
        for action in MenuAction::ALL {
            let (name, place, help) = action.info();
            assert!(!name.is_empty() && !place.is_empty() && !help.is_empty());
        }
    }

    #[test]
    fn odd_queries_never_panic() {
        let entries = vec![entry("Extrude", "Pull")];
        for q in ["", " ", "→", "ÆØÅ", "\u{0}", &"x".repeat(10_000), "( [ *"] {
            let _ = matches(&entries, q);
        }
    }
}
