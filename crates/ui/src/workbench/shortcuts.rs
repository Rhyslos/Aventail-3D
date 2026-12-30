//! The Keys window: a drawn keyboard showing every key the app uses, and
//! the mouse actions under it, opened by **Keys** on the menu bar, next to
//! Help ([decision 0056](../../../../docs/decisions/0056-shortcut-viewer.md),
//! drawn keyboard: [decision 0061](../../../../docs/decisions/0061-drawn-keyboard.md)).
//!
//! The keys are read from the same constants the app acts on (the command
//! list, the tool, mode and file keys), so the window can't drift from
//! what the keys do. Mouse actions, and what a held Shift, Ctrl or Alt
//! does, have no constants and are written out here.
//!
//! Used keys are lit, with a coloured mark for each situation they work
//! in (anywhere, the Model mode, the element modes, while dragging, in
//! menus). Pointing at a key lists its jobs; clicking keeps it listed.
//! The search lights the keys whose jobs match.

use super::Workbench;
use super::{copying, modelling, showing};
use crate::commands::{self, CommandId};
use crate::focus::{self, InSight, Kind};
use crate::keyboard::{self, Cap, KeyId, KeyboardLayout};
use crate::palette::Mode;
use crate::selecting::SelectKeys;
use crate::text::tr;
use crate::{interface_size, objects, project, selecting, settings, theme, transforming, viewport};
use egui::{Color32, Context, Key, KeyboardShortcut, Modifiers, Ui};
use std::collections::BTreeSet;

/// The window's title, and the menu bar button's name.
pub(crate) const VIEWER_TITLE: &str = crate::text!("Keyboard shortcuts");
/// The menu bar button that opens it.
pub(crate) const KEYS_BUTTON: &str = crate::text!("Keys");
/// The search field's hint.
pub(crate) const FILTER_HINT: &str = crate::text!("Find a key or action");
/// The keyboard picker's label.
pub(crate) const LAYOUT_LABEL: &str = crate::text!("Keyboard");
/// The heading over the mouse actions.
pub(crate) const MOUSE_HEADING: &str = crate::text!("Mouse");
/// What the side panel says while no key is pointed at or searched for.
const HINT: &str =
    crate::text!("Point at a key to see what it does. Click a key to keep it shown.");
/// How wide the side panel beside the keyboard is, in key widths.
const DETAILS_KEYS: f32 = 7.5;
/// The key width at which the window's text is its normal size: bigger
/// keys scale the text with them.
const NORMAL_KEY: f32 = 38.0;
/// The largest a key is drawn, in points.
const LARGEST_KEY: f32 = 110.0;
/// The smallest. In a window with no room for a keyboard of these, every key
/// is listed instead, at the text's full size: the text used to get smaller
/// with the keys, so that a larger interface hardly made it larger (F-306).
/// The keyboard can be asked for, and scrolls then.
const LEAST_KEY: f32 = 33.0;
/// How tall everything is, in key widths, at the text scale that goes
/// with them: the search and chips (about 2), the keyboard (6.25), and
/// the mouse actions (about 7).
const HEIGHT_KEYS: f32 = 15.5;
/// How much of the app's window the Keys window takes when it opens.
const SCREEN_SHARE: f32 = 0.9;
/// The widest it opens, as a multiple of its height, so a very wide
/// monitor doesn't stretch it out of proportion.
const WIDEST: f32 = 2.1;

/// Where a key or mouse action works. Each has a colour, marked on the
/// keys and in the lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Situation {
    /// Whatever mode the app is in.
    Anywhere,
    /// The Model mode, with whole objects.
    Model,
    /// The Points, Edges and Polygons modes.
    Editing,
    /// While dragging a gizmo or a tool.
    Dragging,
    /// In the shape list, the tool menu and questions such as "Save
    /// changes?".
    Menus,
    /// Paint mode, where the painter's keys take over (decision 0185).
    Painting,
    /// Sculpt mode, where the sculpting brushes' keys take over (decision
    /// 0304).
    Sculpting,
    /// The Material mode's node canvas, where its keys take over while it
    /// is the part in use (decisions 0258 and 0375).
    Material,
}

impl Situation {
    /// Every situation, in the order shown.
    pub(crate) const ALL: [Self; 8] = [
        Self::Anywhere,
        Self::Model,
        Self::Editing,
        Self::Dragging,
        Self::Menus,
        Self::Painting,
        Self::Sculpting,
        Self::Material,
    ];

    /// Its name, on its chip.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Anywhere => tr("Anywhere"),
            Self::Model => tr("Model mode"),
            Self::Editing => tr("Points, Edges, Polygons"),
            Self::Dragging => tr("While dragging"),
            Self::Menus => tr("Menus and questions"),
            Self::Painting => tr("Paint mode"),
            Self::Sculpting => tr("Sculpt mode"),
            Self::Material => tr("Material mode"),
        }
    }

    /// Its colour, marked on the keys.
    pub(crate) fn colour(self) -> Color32 {
        match self {
            Self::Anywhere => Color32::from_rgb(0x6c, 0x9d, 0xff),
            Self::Model => Color32::from_rgb(0xb1, 0x8c, 0xff),
            Self::Editing => Color32::from_rgb(0xfb, 0x9a, 0x4c),
            Self::Dragging => Color32::from_rgb(0x34, 0xc7, 0x9c),
            Self::Menus => Color32::from_rgb(0xe3, 0xb3, 0x41),
            Self::Painting => Color32::from_rgb(0xe8, 0x6f, 0xa8),
            Self::Sculpting => Color32::from_rgb(0xd9, 0x8c, 0x5f),
            Self::Material => Color32::from_rgb(0x90, 0xbd, 0x5a),
        }
    }
}

/// One job of one key: the key, the keys held with it, what it does and
/// where. For Shift, Ctrl and Alt on their own, what holding them does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Binding {
    pub(crate) key: KeyId,
    pub(crate) modifiers: Modifiers,
    pub(crate) action: String,
    pub(crate) situation: Situation,
}

impl Binding {
    /// Its keys, as the system writes them (Ctrl on Windows and Linux, ⌘
    /// on a Mac).
    pub(crate) fn keys(&self, ctx: &Context) -> String {
        match self.key {
            // Named as this keyboard prints them.
            KeyId::Key(Key::OpenBracket) if self.modifiers.is_none() => {
                crate::text::brackets()[0].to_string()
            }
            KeyId::Key(Key::CloseBracket) if self.modifiers.is_none() => {
                crate::text::brackets()[1].to_string()
            }
            // The key printed so, wherever it is drawn: German's plus.
            KeyId::Key(Key::CloseBracket) => {
                ctx.format_shortcut(&KeyboardShortcut::new(self.modifiers, Key::Plus))
            }
            KeyId::Key(key) => ctx.format_shortcut(&KeyboardShortcut::new(self.modifiers, key)),
            held => crate::trf!("Hold {}", modifier_name(ctx, held)),
        }
    }

    /// Whether `modifier` (Shift, Ctrl or Alt) is held with its key.
    fn held_with(&self, modifier: KeyId) -> bool {
        let m = self.modifiers;
        matches!(self.key, KeyId::Key(_))
            && match modifier {
                KeyId::Shift => m.shift,
                KeyId::Ctrl => m.command || m.ctrl || m.mac_cmd,
                KeyId::Alt => m.alt,
                KeyId::Key(_) => false,
            }
    }
}

/// A mouse action: what it does, how, and where.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MouseLine {
    pub(crate) action: &'static str,
    pub(crate) how: &'static str,
    pub(crate) situation: Situation,
}

/// The window's own state.
#[derive(Debug, Default)]
pub(crate) struct ShortcutViewer {
    pub(crate) open: bool,
    pub(crate) filter: String,
    /// The key clicked, whose jobs stay listed.
    pub(crate) pinned: Option<KeyId>,
    /// The situations switched off with their chips.
    pub(crate) hidden: BTreeSet<Situation>,
    /// Whether the drawn keyboard was asked for in a window too small for it.
    pub(crate) keyboard_all_the_same: bool,
}

fn is_mac(ctx: &Context) -> bool {
    ctx.os() == egui::os::OperatingSystem::Mac
}

/// Shift, Ctrl or Alt as this system calls it.
fn modifier_name(ctx: &Context, key: KeyId) -> &'static str {
    match (key, is_mac(ctx)) {
        (KeyId::Shift, _) => tr("Shift"),
        (KeyId::Ctrl, false) => tr("Ctrl"),
        (KeyId::Ctrl, true) => tr("Cmd"),
        (KeyId::Alt, false) => tr("Alt"),
        (KeyId::Alt, true) => tr("Option"),
        (KeyId::Key(_), _) => "",
    }
}

fn bind(keys: KeyboardShortcut, action: impl Into<String>, situation: Situation) -> Binding {
    Binding {
        key: KeyId::Key(keys.logical_key),
        modifiers: keys.modifiers,
        action: action.into(),
        situation,
    }
}

fn plain(key: Key, action: impl Into<String>, situation: Situation) -> Binding {
    bind(
        KeyboardShortcut::new(Modifiers::NONE, key),
        action,
        situation,
    )
}

fn held(key: KeyId, action: impl Into<String>, situation: Situation) -> Binding {
    Binding {
        key,
        modifiers: Modifiers::NONE,
        action: action.into(),
        situation,
    }
}

/// A command's key, under its name.
fn command(id: CommandId, situation: Situation) -> Option<Binding> {
    let info = id.info();
    Some(bind(info.shortcut?, info.name, situation))
}

/// What each held key does to the selection with `keys` chosen in Settings
/// (decision 0362): the key, its job and how the mouse line writes it.
fn select_jobs(keys: SelectKeys) -> Vec<(KeyId, &'static str)> {
    let add = tr("Add to the selection, with a click or drag");
    let take = tr("Take out of the selection, with a click or drag");
    match keys {
        SelectKeys::CtrlAddsShiftRemoves => vec![(KeyId::Ctrl, add), (KeyId::Shift, take)],
        SelectKeys::ShiftAddsCtrlRemoves => vec![(KeyId::Shift, add), (KeyId::Ctrl, take)],
        SelectKeys::CtrlFlips => vec![(
            KeyId::Ctrl,
            tr("Flip what is selected and what isn't, with a click or drag"),
        )],
        SelectKeys::CtrlAddsAltRemoves => vec![(KeyId::Ctrl, add), (KeyId::Alt, take)],
    }
}

/// The mouse line for adding and removing, with `keys` chosen in Settings.
fn select_line(keys: SelectKeys) -> MouseLine {
    let (action, how) = match keys {
        SelectKeys::CtrlAddsShiftRemoves => (
            tr("Add to / take out of the selection"),
            tr("Ctrl + click / Shift + click"),
        ),
        SelectKeys::ShiftAddsCtrlRemoves => (
            tr("Add to / take out of the selection"),
            tr("Shift + click / Ctrl + click"),
        ),
        SelectKeys::CtrlFlips => (
            tr("Select what isn't selected, unselect what is"),
            tr("Ctrl + click or drag"),
        ),
        SelectKeys::CtrlAddsAltRemoves => (
            tr("Add to / take out of the selection"),
            tr("Ctrl + click / Alt + click"),
        ),
    };
    MouseLine {
        action,
        how,
        situation: Situation::Anywhere,
    }
}

/// `bindings` on the keys they are drawn on with `layout`, each once.
fn placed(bindings: Vec<Binding>, layout: KeyboardLayout) -> Vec<Binding> {
    let mut out: Vec<Binding> = Vec::with_capacity(bindings.len());
    for mut binding in bindings {
        if let KeyId::Key(key) = binding.key {
            let Some(key) = layout.place(key) else {
                continue;
            };
            binding.key = KeyId::Key(key);
        }
        if !out.contains(&binding) {
            out.push(binding);
        }
    }
    out
}

/// Every key's every job, the selection keys being `select_keys`.
pub(crate) fn bindings(select_keys: SelectKeys) -> Vec<Binding> {
    use Situation::*;
    let mut all = vec![
        bind(project::NEW_SHORTCUT, tr("New project"), Anywhere),
        bind(project::OPEN_SHORTCUT, tr("Open a project"), Anywhere),
        bind(project::SAVE_SHORTCUT, tr("Save"), Anywhere),
        bind(project::SAVE_AS_SHORTCUT, tr("Save as"), Anywhere),
        bind(objects::UNDO_SHORTCUT, tr("Undo"), Anywhere),
        bind(objects::REDO_SHORTCUT, tr("Redo"), Anywhere),
        bind(objects::REDO_SHORTCUT_2, tr("Redo"), Anywhere),
        bind(settings::SETTINGS_SHORTCUT, tr("Settings"), Anywhere),
        plain(
            focus::NEXT_PART,
            tr("To the next part of the window: menus, tools, view, panels"),
            Anywhere,
        ),
        bind(
            KeyboardShortcut::new(Modifiers::SHIFT, focus::NEXT_PART),
            tr("To the part of the window before"),
            Anywhere,
        ),
        plain(focus::TO_THE_MENUS, tr("Open the menus"), Anywhere),
        bind(
            KeyboardShortcut::new(Modifiers::SHIFT, focus::RIGHT_CLICK_KEY),
            tr("What a right click opens, at what the keyboard is on"),
            Anywhere,
        ),
        bind(
            interface_size::LARGER,
            tr(interface_size::LARGER_NAME),
            Anywhere,
        ),
        bind(
            interface_size::LARGER_WITHOUT_SHIFT,
            tr(interface_size::LARGER_NAME),
            Anywhere,
        ),
        bind(
            interface_size::SMALLER,
            tr(interface_size::SMALLER_NAME),
            Anywhere,
        ),
        bind(
            interface_size::BACK,
            tr(interface_size::BACK_NAME),
            Anywhere,
        ),
        plain(
            crate::command_search::SEARCH_KEY,
            tr("Search for a command by name"),
            Anywhere,
        ),
    ];

    // Modes.
    all.extend(Mode::ALL.into_iter().filter_map(|mode| {
        Some(plain(
            mode.key()?,
            crate::trf!(
                "{} mode (again: back to Model; with a tool in use: selecting in it)",
                mode.name()
            ),
            Anywhere,
        ))
    }));
    all.push(plain(
        super::BACK_KEY,
        tr(
            "Step back to the Model mode (finishes a slit, puts a tool away; not in the Sculpt, \
             Paint or Material mode)",
        ),
        Anywhere,
    ));

    // Selecting.
    all.extend([
        plain(
            selecting::SELECT_TOOL_KEY,
            tr("Next select tool (Box, Lasso, Paint select)"),
            Anywhere,
        ),
        bind(selecting::SELECT_ALL_SHORTCUT, tr("Select all"), Anywhere),
        bind(selecting::INVERT_SHORTCUT, tr("Invert the selection"), Anywhere),
        bind(
            selecting::CONNECTED_SHORTCUT,
            tr("Select connected: the whole part the selection is on (in the UV Editor or the UV mode, the whole pieces)"),
            Anywhere,
        ),
        bind(objects::DESELECT_SHORTCUT, tr("Select nothing"), Anywhere),
    ]);
    all.extend(
        select_jobs(select_keys)
            .into_iter()
            .map(|(key, action)| held(key, action, Anywhere)),
    );

    // Move, rotate and scale.
    all.extend(transforming::TOOL_KEYS.iter().map(|(key, tool)| {
        plain(
            *key,
            crate::trf!("{} (in the UV Editor too)", tool.name()),
            Anywhere,
        )
    }));
    all.extend(transforming::LOCK_KEYS.iter().map(|(keys, axis)| {
        bind(
            *keys,
            crate::trf!("Lock {}", ["X", "Y", "Z"][*axis]),
            Anywhere,
        )
    }));
    all.extend([
        plain(transforming::AXES_KEY, tr("World or object axes"), Anywhere),
        held(KeyId::Shift, tr("Ten times finer"), Dragging),
        held(
            KeyId::Ctrl,
            tr("Snap (or not, when snapping is on)"),
            Dragging,
        ),
        held(
            KeyId::Ctrl,
            tr("While orbiting: snap to the view dice's sides"),
            Anywhere,
        ),
        plain(Key::Escape, tr("Cancel the drag"), Dragging),
        plain(Key::Escape, tr("Cancel Pivot to object"), Model),
        plain(
            Key::Escape,
            tr("Stop a running script (only while one runs)"),
            Anywhere,
        ),
        plain(
            super::scripting::SCRIPTS_PANEL_KEY.logical_key,
            tr("Show or put away the Scripts panel"),
            Anywhere,
        ),
    ]);

    // Modelling.
    all.push(plain(
        crate::tool_menu::TOOL_MENU_KEY,
        tr("Tool menu: every tool for the mode, at the mouse (in the UV Editor, the UV tools)"),
        Anywhere,
    ));
    all.extend(
        commands::MODELLING_RING
            .iter()
            .filter_map(|c| command(*c, Editing)),
    );
    all.extend(
        [CommandId::DeleteElements, CommandId::Dissolve]
            .into_iter()
            .filter_map(|c| command(c, Editing)),
    );
    all.extend([
        bind(
            modelling::WELD_TARGET_KEYS,
            tr("Weld onto a point"),
            Editing,
        ),
        plain(
            Key::Escape,
            tr("Cancel a slit (takes its cut back)"),
            Editing,
        ),
        plain(Key::Enter, tr("Finish a slit"), Editing),
        plain(
            Key::Enter,
            tr("Do it: the tool in use, by its numbers in the Attributes panel"),
            Editing,
        ),
        plain(
            Key::Escape,
            tr("Let go of what a tool's numbers show, before it is done"),
            Editing,
        ),
        plain(
            super::uv_pieces::STITCH_KEY,
            tr("Stitch the selected edges (in the UV Editor)"),
            Editing,
        ),
        plain(
            super::uv_pieces::CUT_KEY,
            tr("Cut along the selected edges (in the UV Editor)"),
            Editing,
        ),
        plain(
            Key::Enter,
            tr("Finish the curve being drawn (Draw curve)"),
            Model,
        ),
        plain(
            Key::Escape,
            tr("Cancel the curve being drawn (Draw curve)"),
            Model,
        ),
        plain(
            Key::Backspace,
            tr("Take back the last point of the curve being drawn"),
            Model,
        ),
        held(
            KeyId::Ctrl,
            tr(
                "With the wheel: a tool's count (segments, cuts) while using it; \
             otherwise grow or shrink the selection",
            ),
            Editing,
        ),
        held(
            KeyId::Alt,
            tr("With Shift: slide points along their edges, dragging the Move gizmo"),
            Editing,
        ),
        held(
            KeyId::Alt,
            tr("A ring instead of a loop, with a double-click"),
            Editing,
        ),
    ]);

    // Objects.
    all.extend(
        [
            CommandId::MakeEditable,
            CommandId::Group,
            CommandId::Ungroup,
        ]
        .into_iter()
        .filter_map(|c| command(c, Model)),
    );
    all.extend(command(CommandId::ShapeList, Anywhere));
    all.extend([
        bind(
            KeyboardShortcut::new(Modifiers::SHIFT, crate::shape_picker::SHAPE_LIST_KEY),
            tr("Shape list, from the last shape"),
            Anywhere,
        ),
        bind(
            KeyboardShortcut::new(Modifiers::ALT, crate::shape_picker::SHAPE_LIST_KEY),
            tr("More shapes (icosphere, torus, gear, stairs and the rest)"),
            Anywhere,
        ),
        bind(
            objects::DELETE_SHORTCUT,
            tr("Delete the selected objects, or the modifier clicked in a list"),
            Model,
        ),
        plain(
            Key::Backspace,
            tr("Delete the selected objects, or the modifier clicked in a list"),
            Model,
        ),
        bind(copying::COPY_KEYS, tr("Copy objects"), Model),
        bind(copying::PASTE_KEYS, tr("Paste copies"), Model),
        bind(
            copying::COPY_INSTANCES_KEYS,
            tr("Copy objects (for instances)"),
            Model,
        ),
        bind(copying::PASTE_INSTANCES_KEYS, tr("Paste instances"), Model),
        bind(showing::HIDE_KEYS, tr("Hide the selection"), Anywhere),
        bind(showing::ISOLATE_KEYS, tr("Isolate the selection"), Anywhere),
        bind(showing::SHOW_ALL_KEYS, tr("Show everything"), Anywhere),
        bind(showing::SHOW_ALL_KEYS_TOO, tr("Show everything"), Anywhere),
    ]);

    // The view.
    // In the UV Editor too, while the mouse is over it (decision 0096).
    for (frame, editor) in [
        (viewport::Frame::All, tr("the texture square")),
        (viewport::Frame::Selected, tr("the selection's UVs")),
    ] {
        all.push(plain(
            frame.key(),
            crate::trf!("{} (in the UV Editor: {})", frame.label(), editor),
            Anywhere,
        ));
    }
    all.extend(
        viewport::VIEW_KEYS
            .iter()
            .map(|(key, kind)| plain(*key, crate::trf!("{} view", kind.name()), Anywhere)),
    );
    all.extend([
        plain(viewport::FOUR_VIEWS_KEY, tr("All four views"), Anywhere),
        plain(
            viewport::PROJECTION_KEY,
            tr("Perspective or orthographic"),
            Anywhere,
        ),
        held(
            KeyId::Alt,
            tr("Orbit, pan and zoom with a left, middle or right drag (standard navigation)"),
            Anywhere,
        ),
    ]);

    // Menus and questions.
    all.extend([
        plain(
            Key::Escape,
            tr("Close the shape list, tool menu, question or window"),
            Menus,
        ),
        plain(
            Key::Enter,
            tr("Choose (shape list, tool menu); Save (\"Save changes?\")"),
            Menus,
        ),
        plain(Key::Space, tr("Choose (shape list, tool menu)"), Menus),
        plain(
            Key::ArrowDown,
            tr("Next in the shape list or tool menu"),
            Menus,
        ),
        plain(
            Key::ArrowUp,
            tr("Back in the shape list or tool menu"),
            Menus,
        ),
        plain(Key::ArrowRight, tr("Next in the tool menu"), Menus),
        plain(Key::ArrowLeft, tr("Back in the tool menu"), Menus),
        bind(
            super::DISCARD_SHORTCUT,
            tr("Don't save (in the \"Save changes?\" question)"),
            Menus,
        ),
    ]);

    // Paint mode (Substance Painter's keys, decisions 0179 to 0185).
    all.extend([
        plain(Key::Num1, tr("Paint brush"), Painting),
        plain(Key::Num2, tr("Eraser"), Painting),
        plain(Key::Num3, tr("Projection"), Painting),
        plain(Key::Num4, tr("Polygon fill"), Painting),
        plain(Key::Num5, tr("Smudge"), Painting),
        plain(Key::Num6, tr("Clone"), Painting),
        plain(Key::Num7, tr("Blur"), Painting),
        plain(Key::Num8, tr("Fill the layer"), Painting),
        plain(Key::Num9, tr("Blend seams"), Painting),
        plain(Key::P, tr("Pick the colour under the mouse"), Painting),
        plain(Key::D, tr("Smoothing on or off"), Painting),
        plain(Key::L, tr("Mirror painting on or off"), Painting),
        plain(Key::OpenBracket, tr("Brush smaller"), Painting),
        plain(Key::CloseBracket, tr("Brush bigger"), Painting),
        plain(
            Key::Delete,
            tr("Delete the chosen paint layer, or its mask when that is chosen"),
            Painting,
        ),
        plain(
            Key::Backspace,
            tr("Delete the chosen paint layer, or its mask when that is chosen"),
            Painting,
        ),
        plain(Key::Escape, tr("Leave Paint mode"), Painting),
    ]);

    // Sculpt mode (decisions 0304, 0306, 0308, 0310 and 0312; the plan's
    // choices, still to review).
    all.extend([
        plain(Key::Num1, tr("Draw brush"), Sculpting),
        plain(Key::Num2, tr("Clay strips brush"), Sculpting),
        plain(Key::Num3, tr("Inflate brush"), Sculpting),
        plain(Key::Num4, tr("Crease brush"), Sculpting),
        plain(Key::Num5, tr("Flatten brush"), Sculpting),
        plain(Key::Num6, tr("Grab brush"), Sculpting),
        plain(Key::Num7, tr("Snake hook brush"), Sculpting),
        plain(
            Key::Num9,
            tr("Mask brush; again: box mask, then lasso mask"),
            Sculpting,
        ),
        plain(
            Key::Delete,
            tr("Delete the layer clicked in Edit layers"),
            Sculpting,
        ),
        plain(
            Key::Backspace,
            tr("Delete the layer clicked in Edit layers"),
            Sculpting,
        ),
        plain(Key::OpenBracket, tr("Brush smaller"), Sculpting),
        plain(Key::CloseBracket, tr("Brush bigger"), Sculpting),
        plain(
            Key::OpenBracket,
            tr("UV, seam and cage brushes: smaller"),
            Editing,
        ),
        plain(
            Key::CloseBracket,
            tr("UV, seam and cage brushes: bigger"),
            Editing,
        ),
        plain(
            Key::OpenBracket,
            tr("Painting on a Painted box: brush smaller"),
            Material,
        ),
        plain(
            Key::CloseBracket,
            tr("Painting on a Painted box: brush bigger"),
            Material,
        ),
        plain(Key::L, tr("Symmetry on or off"), Sculpting),
        bind(
            KeyboardShortcut::new(Modifiers::COMMAND, Key::I),
            tr("Invert the mask"),
            Sculpting,
        ),
        bind(
            KeyboardShortcut::new(Modifiers::ALT, Key::M),
            tr("Clear the mask"),
            Sculpting,
        ),
        bind(
            KeyboardShortcut::new(Modifiers::COMMAND, Key::R),
            tr("Remesh for sculpting"),
            Sculpting,
        ),
        plain(Key::D, tr("Smoothing on or off"), Sculpting),
        held(KeyId::Shift, tr("Smooth, with any brush"), Sculpting),
        held(KeyId::Ctrl, tr("Dig in instead of building up"), Sculpting),
        plain(Key::Tab, tr("Stays in Sculpt mode"), Sculpting),
        plain(
            Key::Escape,
            tr("Cancel the stroke; otherwise leave Sculpt mode"),
            Sculpting,
        ),
    ]);

    // The Material mode's node canvas (decision 0258), while it is
    // the part in use.
    {
        use crate::material as m;
        all.extend([
            plain(
                m::BOX_SEARCH_KEY,
                tr("Add a box: the box search, at the pointer"),
                Material,
            ),
            plain(
                m::COMMENT_KEY,
                tr("A comment frame round the selected boxes"),
                Material,
            ),
            plain(
                m::FRAME_KEY,
                tr("Frame the selected boxes (or all)"),
                Material,
            ),
            plain(
                m::REMOVE_KEY,
                tr("Remove the selected boxes, or the selected reroute dot"),
                Material,
            ),
            plain(
                m::DISSOLVE_KEY,
                tr("Remove the selected boxes, keeping the wire through"),
                Material,
            ),
            bind(m::COPY_KEYS, tr("Copy the selected boxes (on the shape canvas: pieces)"), Material),
            bind(m::PASTE_KEYS, tr("Paste boxes at the pointer (on the shape canvas: pieces)"), Material),
            bind(
                m::LINKED_COPY_KEYS,
                tr("Copy boxes, for linked copies of your own boxes (on the shape canvas: pieces)"),
                Material,
            ),
            bind(
                m::LINKED_PASTE_KEYS,
                tr("Paste, your own boxes linked to the ones copied (on the shape canvas: linked copies of pieces)"),
                Material,
            ),
            bind(
                m::OWN_BOX_KEYS,
                tr("Make your own box of the selected boxes (on the shape canvas: group pieces)"),
                Material,
            ),
            bind(
                m::OPEN_BOX_KEYS,
                tr("Open your own box back up into its boxes (on the shape canvas: ungroup)"),
                Material,
            ),
            plain(
                Key::Escape,
                tr("Close the box search or a note; cancel a drag"),
                Material,
            ),
            plain(
                super::BACK_KEY,
                tr("Back out of your own box (Tab never leaves the Material mode)"),
                Material,
            ),
            // The shape canvas (decision 0273), while it is the part in use;
            // Q, W, R, S and T are the app's own tool keys there too.
            plain(Key::P, tr("Shape canvas: the pen"), Material),
            plain(Key::B, tr("Shape canvas: basic shapes"), Material),
            plain(
                Key::M,
                tr("Shape canvas: the mirror line on or off"),
                Material,
            ),
            plain(
                Key::Enter,
                tr("Shape canvas: finish a pen line without closing it"),
                Material,
            ),
        ]);
    }
    all
}

/// Every mouse action.
pub(crate) fn mouse(select_keys: SelectKeys) -> Vec<MouseLine> {
    use Situation::*;
    let line = |action, how, situation| MouseLine {
        action,
        how,
        situation,
    };
    vec![
        line(tr("Select"), tr("Click"), Anywhere),
        line(tr("Paint"), tr("Left drag"), Painting),
        line(
            tr("A straight line from the last stroke"),
            tr("Shift + click"),
            Painting,
        ),
        line(
            tr("The same line level, upright or at 45°"),
            tr("Ctrl + Shift + click"),
            Painting,
        ),
        line(
            tr("A shape: move it, size it, turn it (Shapes tool)"),
            tr("Left drag, on it or its handles"),
            Painting,
        ),
        line(
            tr("Brush size (sideways) and hardness (up and down)"),
            tr("Ctrl + right drag"),
            Painting,
        ),
        line(
            tr("Brush flow"),
            tr("Ctrl + left drag (sideways)"),
            Painting,
        ),
        line(
            tr("Turn the brush, or lean growing leaves further out"),
            tr("Ctrl + left drag (up and down)"),
            Painting,
        ),
        line(tr("Sculpt"), tr("Left drag"), Sculpting),
        line(tr("Dig in"), tr("Ctrl + left drag"), Sculpting),
        line(tr("Smooth"), tr("Shift + left drag"), Sculpting),
        line(
            tr("A straight stroke (Stroke: Line)"),
            tr("Left drag, let go"),
            Sculpting,
        ),
        line(
            tr("A stamp, sized and turned by the drag (Stroke: Drag a stamp)"),
            tr("Left drag from where it goes"),
            Sculpting,
        ),
        line(
            tr("Grab, Elastic grab, Snake hook: pull the surface"),
            tr("Left drag from the surface"),
            Sculpting,
        ),
        line(
            tr("Brush size (sideways) and strength (up and down)"),
            tr("Ctrl + right drag"),
            Sculpting,
        ),
        line(tr("Grow / shrink the mask"), tr("Ctrl + wheel"), Sculpting),
        line(
            tr("Box or lasso mask (Ctrl: unmask)"),
            tr("Left drag, with 9 pressed again"),
            Sculpting,
        ),
        line(
            tr("Move, turn or scale the unmasked part"),
            tr("W, R, S or T, then drag the gizmo"),
            Sculpting,
        ),
        line(
            tr("Set where clone copies from"),
            tr("V + click (with the clone brush)"),
            Painting,
        ),
        line(
            tr("Show only one paint layer, and all again"),
            tr("Alt + click its eye"),
            Painting,
        ),
        line(tr("Move a paint layer"), tr("Drag its row"), Painting),
        select_line(select_keys),
        line(tr("Box, lasso or brush select"), tr("Drag"), Anywhere),
        line(
            tr("Orbit, pan, zoom"),
            tr(
                "Your navigation controls (Options menu); as standard right drag, middle drag \
             and the wheel, and Alt + left, middle or right drag",
            ),
            Anywhere,
        ),
        line(
            tr("Look from a side of the view dice (bottom-left corner)"),
            tr("Click a face, edge or corner; Ctrl + click: the opposite side"),
            Anywhere,
        ),
        line(
            tr("Select a loop / ring"),
            tr("Double-click / Alt + double-click"),
            Editing,
        ),
        line(
            tr("Grow / shrink the selection"),
            tr("Ctrl + wheel"),
            Editing,
        ),
        line(
            tr("A tool's count (segments, cuts)"),
            tr("Ctrl + wheel, while using the tool"),
            Editing,
        ),
        line(
            tr("Slide points along their edges"),
            tr("Shift + Alt + drag the Move gizmo"),
            Editing,
        ),
        line(
            tr("The quad menu (switched on in Settings → Interface)"),
            tr("Right-click in the viewport"),
            Anywhere,
        ),
        line(tr("Cancel a drag"), tr("Right-click (or Esc)"), Dragging),
        line(
            tr("Draw curve: a sharp point / a smooth bend"),
            tr("Click / press and drag"),
            Model,
        ),
        line(
            tr("Draw curve: finish / close the curve"),
            tr("Right-click (or Enter) / click its first point"),
            Model,
        ),
        line(
            tr("Switch a curve's point between sharp and smooth"),
            tr("Double-click it (Points mode)"),
            Editing,
        ),
        line(
            tr("Add a point to a curve, keeping its shape"),
            tr("Double-click its line (Points mode)"),
            Editing,
        ),
        line(
            tr("Draw curve: carry a selected curve on from an end"),
            tr("Click the end first"),
            Model,
        ),
        line(
            tr("Join two curve end points: weld at the middle / a straight stretch"),
            tr("M / A (Points mode, the two ends selected)"),
            Editing,
        ),
        line(
            tr("Connect two boxes"),
            tr("Drag from a box's dot to another box's dot"),
            Material,
        ),
        line(
            tr("Add a box and connect it"),
            tr("Drag from a dot and let go on empty canvas"),
            Material,
        ),
        line(
            tr("Disconnect a wire"),
            tr("Drag its end away from the dot"),
            Material,
        ),
        line(
            tr("Add a box"),
            tr("Right-click on empty canvas (or Space)"),
            Material,
        ),
        line(tr("Move boxes"), tr("Drag a box"), Material),
        line(
            tr("Pan / zoom the canvas"),
            tr("Middle drag / the wheel"),
            Material,
        ),
        line(
            tr("Look through a box in the preview"),
            tr("Click its picture"),
            Material,
        ),
        line(
            tr("Move a comment frame with what's inside / size it"),
            tr("Drag its title / its edges"),
            Material,
        ),
        line(
            tr("Rename a comment frame"),
            tr("Double-click its title"),
            Material,
        ),
        line(
            tr("See inside your own box"),
            tr("Double-click it"),
            Material,
        ),
        line(
            tr("Bypass a box, or switch it back on"),
            tr("Click the switch on its title, or right-click it: Bypass"),
            Material,
        ),
        line(
            tr("Add a reroute dot to a wire / move it"),
            tr("Click the wire / drag the dot"),
            Material,
        ),
        line(
            tr("Open a Shape box's canvas"),
            tr("Double-click it"),
            Material,
        ),
        line(
            tr("Shape canvas: a corner / a curve; close the shape"),
            tr("Click / drag with the pen; click the first point"),
            Material,
        ),
        line(
            tr("Shape canvas: draw a cut-out"),
            tr("Alt + click the first point"),
            Material,
        ),
        line(
            tr("Shape canvas: edit a piece's points"),
            tr("Double-click it"),
            Material,
        ),
    ]
}

/// Whether `text` holds every word of `filter`, ignoring case.
fn matches(text: &str, filter: &str) -> bool {
    let text = text.to_lowercase();
    filter
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// What the search looks through for a binding: its job and its keys.
fn search_text(binding: &Binding, ctx: &Context) -> String {
    format!("{} {}", binding.action, binding.keys(ctx))
}

/// What a drawn key says on this system (a Mac's Cmd and Option where a PC
/// has Ctrl and Alt).
fn cap_label(cap: &Cap, ctx: &Context) -> String {
    match cap.id {
        Some(id @ (KeyId::Ctrl | KeyId::Alt)) => modifier_name(ctx, id).to_string(),
        _ => cap.label.clone(),
    }
}

/// How a key is drawn this frame.
#[derive(Default)]
struct CapState {
    /// Its jobs in the situations shown.
    situations: BTreeSet<Situation>,
    /// Whether a job of it matches the search.
    found: bool,
}

impl Workbench {
    /// The menu bar's Keys button: opens or closes the window.
    pub(super) fn keys_button(&mut self, ui: &mut Ui) {
        let wide = crate::overflow::menu_width(ui, tr(KEYS_BUTTON));
        if !crate::overflow::has_room(ui, wide) {
            return;
        }
        let response = ui
            .add(egui::Button::selectable(
                self.shortcuts.open,
                tr(KEYS_BUTTON),
            ))
            .on_hover_text(tr(
                "Every keyboard shortcut and mouse action, on a drawn keyboard",
            ));
        if response.clicked() {
            self.shortcuts.open = !self.shortcuts.open;
        }
    }

    /// The keyboard the window draws: the one picked there, or the one
    /// guessed from the system language.
    pub(crate) fn keyboard_layout(&self) -> KeyboardLayout {
        self.viewport
            .options()
            .keyboard
            .unwrap_or(self.system_keyboard)
    }

    /// Guesses the keyboard from the system language (such as `nb-NO`),
    /// for the Keys window until one is picked there.
    pub fn set_system_language(&mut self, language: &str) {
        self.system_keyboard = KeyboardLayout::guess(language);
    }

    /// The window, while open.
    pub(super) fn shortcut_window(&mut self, ctx: &Context) {
        if !self.shortcuts.open {
            return;
        }
        let mut layout = self.keyboard_layout();
        let picked = layout;
        let select_keys = self.viewport.options().select_keys;
        let bindings = placed(bindings(select_keys), layout);
        // Esc closes it, as it closes every window (decision 0126), unless
        // a text box (the search) has the keyboard.
        let typing = crate::focus::in_use(ctx);
        let mut open =
            typing || !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let viewer = &mut self.shortcuts;
        // It opens as big as fits comfortably: most of the app's window,
        // but no wider than about twice its height.
        let screen = ctx.content_rect();
        let height = screen.height() * SCREEN_SHARE;
        let width = (screen.width() * SCREEN_SHARE).min(height * WIDEST);
        // (Its frame and title take their part of a small one.)
        let most = screen.size() - egui::vec2(20.0, 50.0);
        egui::Window::new(tr(VIEWER_TITLE))
            // Its own id, so a size remembered from before it grew is
            // forgotten.
            .id(egui::Id::new("keys window, drawn keyboard"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([width, height])
            .max_size(most.max(egui::vec2(120.0, 80.0)))
            // In the middle, clear of the menu bar.
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .show(ctx, |ui| {
                focus::keep(ui, Kind::Window);
                let room = key_width(ui.available_size());
                let small = room < LEAST_KEY;
                // (Text is never smaller than elsewhere in the app.)
                let unit = if small { NORMAL_KEY } else { room };
                scale_text(ui, (unit / NORMAL_KEY).max(1.0));
                header(ui, viewer, &mut layout, small);
                ui.separator();
                let caps = keyboard::caps(layout);
                let listed = small && !viewer.keyboard_all_the_same;
                egui::ScrollArea::new([small && !listed, true])
                    .auto_shrink([false, false])
                    .show_in_sight(ui, |ui| {
                        if listed {
                            every_key(ui, viewer, &bindings);
                        } else {
                            keyboard_and_jobs(ui, viewer, &caps, &bindings, unit);
                        }
                        ui.add_space((unit * 0.3).round());
                        mouse_section(ui, viewer, select_keys);
                    });
            });
        self.shortcuts.open = open;
        if layout != picked {
            self.viewport.options_mut().keyboard = Some(layout);
        }
    }
}

/// The drawn keyboard, and beside it what the key pointed at does.
fn keyboard_and_jobs(
    ui: &mut Ui,
    viewer: &mut ShortcutViewer,
    caps: &[Cap],
    bindings: &[Binding],
    unit: f32,
) {
    ui.horizontal_top(|ui| {
        let hovered = focus::one_stop(ui, "keys", |ui| {
            draw_keyboard(ui, viewer, caps, bindings, unit)
        });
        // A line between the keyboard and the jobs, as tall as
        // the keyboard.
        let (line, _) = ui.allocate_exact_size(
            egui::vec2((unit * 0.6).round(), keyboard::SIZE.1 * unit),
            egui::Sense::hover(),
        );
        ui.painter().vline(
            line.center().x.round(),
            line.y_range(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        ui.vertical(|ui| {
            ui.set_width(unit * DETAILS_KEYS);
            details(ui, viewer, caps, bindings, hovered.or(viewer.pinned));
        });
    });
}

/// Every key used, in a list, narrowed by the search and the chips.
fn every_key(ui: &mut Ui, viewer: &ShortcutViewer, bindings: &[Binding]) {
    let ctx = ui.ctx().clone();
    let mut any = false;
    for situation in Situation::ALL {
        let mut here = visible(bindings, viewer)
            .filter(|b| b.situation == situation)
            .filter(|b| matches(&search_text(b, &ctx), &viewer.filter))
            .peekable();
        if here.peek().is_none() {
            continue;
        }
        any = true;
        let heading = ui.label(egui::RichText::new(situation.name()).strong());
        focus::heading(&heading, 2);
        for b in here {
            job_row(ui, b);
        }
        ui.add_space(8.0);
    }
    if !any {
        ui.label(egui::RichText::new(tr("No keys match.")).color(theme::TEXT_WEAK));
    }
}

/// The width of a drawn key that fills `size` (the window's inside):
/// the keyboard and the side panel across, everything down.
fn key_width(size: egui::Vec2) -> f32 {
    let across = size.x / (keyboard::SIZE.0 + DETAILS_KEYS + 1.0);
    let down = size.y / HEIGHT_KEYS;
    across.min(down).min(LARGEST_KEY).floor()
}

/// Makes the window's text and spacing `scale` times their normal size,
/// to go with the drawn keys.
fn scale_text(ui: &mut Ui, scale: f32) {
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= scale;
    }
    // Spacing stays on whole points, so widgets line up with the pixels.
    let spacing = &mut style.spacing;
    spacing.item_spacing = (spacing.item_spacing * scale).round();
    spacing.button_padding = (spacing.button_padding * scale).round();
    spacing.interact_size = (spacing.interact_size * scale).round();
    spacing.icon_width = (spacing.icon_width * scale).round();
    spacing.icon_width_inner = (spacing.icon_width_inner * scale).round();
    spacing.icon_spacing = (spacing.icon_spacing * scale).round();
    spacing.combo_width = (spacing.combo_width * scale).round();
    spacing.text_edit_width = (spacing.text_edit_width * scale).round();
}

/// What shows in a `small` window: the keys as a list, or on a keyboard.
pub(crate) const AS_A_LIST: &str = crate::text!("As a list");
pub(crate) const DRAWN: &str = crate::text!("On a keyboard");

/// The search, the keyboard picker and the situation chips; in a `small`
/// window the choice between the list and the drawn keyboard too.
fn header(ui: &mut Ui, viewer: &mut ShortcutViewer, layout: &mut KeyboardLayout, small: bool) {
    ui.horizontal_wrapped(|ui| {
        let filter = ui.add(
            egui::TextEdit::singleline(&mut viewer.filter)
                .hint_text(tr(FILTER_HINT))
                .desired_width((ui.spacing().text_edit_width * 0.8).round()),
        );
        (ui.ctx()).accesskit_node_builder(filter.id, |node| node.set_label(tr(FILTER_HINT)));
        focus::offer(ui, &filter, true);
        egui::ComboBox::from_label(tr(LAYOUT_LABEL))
            .selected_text(layout.name())
            .show_ui(ui, |ui| {
                for choice in KeyboardLayout::ALL {
                    ui.selectable_value(layout, choice, choice.name());
                }
            })
            .response
            .on_hover_text(tr(
                "Which keyboard to draw. Letters follow what is printed on your keys; \
                 the number row is always 1 to 0.",
            ));
        if small {
            let shown = &mut viewer.keyboard_all_the_same;
            for (drawn, name) in [(false, tr(AS_A_LIST)), (true, tr(DRAWN))] {
                if ui.selectable_label(*shown == drawn, name).clicked() {
                    *shown = drawn;
                }
            }
        }
    });
    // The situations, each a chip with its colour: click one to hide or
    // show its keys.
    ui.horizontal_wrapped(|ui| {
        focus::together(ui);
        ui.spacing_mut().item_spacing.x = (ui.spacing().item_spacing.x * 0.5).round();
        for situation in Situation::ALL {
            let shown = !viewer.hidden.contains(&situation);
            let colour = situation.colour();
            ui.label(egui::RichText::new("●").color(if shown {
                colour
            } else {
                theme::TEXT_WEAK.gamma_multiply(0.5)
            }));
            let text = egui::RichText::new(situation.name()).color(if shown {
                theme::TEXT_STRONG
            } else {
                theme::TEXT_WEAK
            });
            let chip = if shown {
                egui::Button::new(text)
                    .fill(colour.gamma_multiply(0.18))
                    .stroke(egui::Stroke::new(1.0, colour.gamma_multiply(0.6)))
            } else {
                egui::Button::new(text)
                    .fill(Color32::TRANSPARENT)
                    .stroke(egui::Stroke::new(1.0, theme::HOVER))
            };
            let chip = ui
                .add(chip.corner_radius(ui.spacing().interact_size.y * 0.5))
                .on_hover_text(tr("Click to hide or show the keys for this situation"));
            if chip.clicked() {
                if shown {
                    viewer.hidden.insert(situation);
                } else {
                    viewer.hidden.remove(&situation);
                }
            }
            ui.add_space(ui.spacing().item_spacing.x * 2.0);
        }
    });
}

/// The bindings shown: those whose situation is not switched off.
fn visible<'b>(
    bindings: &'b [Binding],
    viewer: &ShortcutViewer,
) -> impl Iterator<Item = &'b Binding> {
    let hidden = viewer.hidden.clone();
    bindings
        .iter()
        .filter(move |b| !hidden.contains(&b.situation))
}

/// Draws the keyboard, filling the width left beside the side panel.
/// Returns the key pointed at, if any.
fn draw_keyboard(
    ui: &mut Ui,
    viewer: &mut ShortcutViewer,
    caps: &[Cap],
    bindings: &[Binding],
    unit: f32,
) -> Option<KeyId> {
    let ctx = ui.ctx().clone();
    let scale = unit / NORMAL_KEY;
    let gap = unit * 0.1;
    let corner = unit * 0.1;
    let (area, _) = ui.allocate_exact_size(
        egui::vec2(keyboard::SIZE.0 * unit, keyboard::SIZE.1 * unit),
        egui::Sense::hover(),
    );
    let searching = !viewer.filter.trim().is_empty();
    let accent = theme::accent(&ctx).colors();
    let mut hovered = None;
    for (index, cap) in caps.iter().enumerate() {
        let rect = egui::Rect::from_min_size(
            area.min + egui::vec2(cap.x * unit, cap.y * unit),
            egui::vec2(cap.w * unit - gap, cap.h * unit - gap),
        );
        let mut state = CapState::default();
        if let Some(id) = cap.id {
            for b in visible(bindings, viewer).filter(|b| b.key == id) {
                state.situations.insert(b.situation);
                state.found |= searching && matches(&search_text(b, &ctx), &viewer.filter);
            }
        }
        let label = cap_label(cap, &ctx);
        let used = !state.situations.is_empty();
        let mut is_hovered = false;
        // Every printed key can be pointed at (and found by screen
        // readers and tests); keys the app reads can be clicked.
        if !label.is_empty() {
            let sense = if cap.id.is_some() {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let mut response = ui.interact(rect, ui.id().with(("key", index)), sense);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    crate::trf!("Key {}", label),
                )
            });
            // (Two keys can have one word: Shift, Ctrl, Enter.)
            let twins = caps.iter().filter(|c| cap_label(c, &ctx) == label).count();
            if twins > 1 {
                let side = match rect.center().x < area.center().x {
                    true => tr("on the left"),
                    false => tr("on the right"),
                };
                response = focus::call(response, crate::trf!("Key {}, {}", label, side));
            }
            if response.hovered() {
                hovered = cap.id;
                is_hovered = cap.id.is_some();
            }
            if let Some(id) = cap.id.filter(|_| response.clicked()) {
                viewer.pinned = if viewer.pinned == Some(id) {
                    None
                } else {
                    Some(id)
                };
            }
        }
        let pinned = cap.id.is_some() && viewer.pinned == cap.id;
        let lit = used && (!searching || state.found);
        let fill = if pinned {
            accent.fill
        } else if is_hovered {
            Color32::from_rgb(0x4a, 0x4a, 0x4a)
        } else if lit {
            Color32::from_rgb(0x3a, 0x3a, 0x3a)
        } else {
            theme::FIELD
        };
        let painter = ui.painter();
        painter.rect_filled(rect, corner, fill);
        let outline = if state.found {
            egui::Stroke::new(2.0 * scale, accent.light)
        } else {
            egui::Stroke::new(1.0, theme::BORDER)
        };
        painter.rect_stroke(rect, corner, outline, egui::StrokeKind::Inside);
        let text_colour = if pinned || lit {
            theme::TEXT_STRONG
        } else if used {
            theme::TEXT_WEAK
        } else {
            Color32::from_rgb(0x5a, 0x5a, 0x5a)
        };
        let size = if label.chars().count() > 3 {
            unit * 0.26
        } else {
            unit * 0.36
        };
        painter.text(
            rect.center() - egui::vec2(0.0, unit * 0.06),
            egui::Align2::CENTER_CENTER,
            &label,
            egui::FontId::proportional(size),
            text_colour,
        );
        // A small coloured mark for each situation it works in.
        let mark = egui::vec2(unit * 0.16, 3.0 * scale);
        for (i, situation) in state.situations.iter().enumerate() {
            let min = rect.left_bottom()
                + egui::vec2(
                    5.0 * scale + i as f32 * (mark.x + 2.0 * scale),
                    -7.0 * scale,
                );
            let colour = if lit || pinned {
                situation.colour()
            } else {
                situation.colour().gamma_multiply(0.35)
            };
            painter.rect_filled(egui::Rect::from_min_size(min, mark), 1.0, colour);
        }
    }
    hovered
}

/// The name of a key, as drawn.
fn key_name(caps: &[Cap], id: KeyId, ctx: &Context) -> String {
    caps.iter()
        .find(|c| c.id == Some(id))
        .map(|c| cap_label(c, ctx))
        .unwrap_or_default()
}

/// One job, in the side panel or the search's matches.
fn job_row(ui: &mut Ui, binding: &Binding) {
    ui.horizontal_top(|ui| {
        ui.label(egui::RichText::new("●").color(binding.situation.colour()))
            .on_hover_text(binding.situation.name());
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(binding.keys(ui.ctx()))
                    .monospace()
                    .color(theme::TEXT_WEAK),
            );
            ui.add(egui::Label::new(&binding.action).wrap());
        });
    });
}

/// The side panel: the jobs of the key pointed at or clicked, or the
/// search's matches, or a hint.
fn details(
    ui: &mut Ui,
    viewer: &ShortcutViewer,
    caps: &[Cap],
    bindings: &[Binding],
    focus: Option<KeyId>,
) {
    let ctx = ui.ctx().clone();
    if let Some(id) = focus {
        ui.label(egui::RichText::new(focus_title(caps, id, &ctx)).strong());
        ui.add_space(4.0);
        let own: Vec<&Binding> = visible(bindings, viewer).filter(|b| b.key == id).collect();
        let with: Vec<&Binding> = visible(bindings, viewer)
            .filter(|b| b.held_with(id))
            .collect();
        if own.is_empty() && with.is_empty() {
            ui.label(egui::RichText::new(tr("Not used.")).color(theme::TEXT_WEAK));
        }
        for b in &own {
            job_row(ui, b);
        }
        if !with.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tr("Held with")).strong());
            for b in &with {
                job_row(ui, b);
            }
        }
        return;
    }
    if !viewer.filter.trim().is_empty() {
        let found: Vec<&Binding> = visible(bindings, viewer)
            .filter(|b| matches(&search_text(b, &ctx), &viewer.filter))
            .collect();
        let n = found.len();
        ui.label(
            egui::RichText::new(match n {
                0 => tr("No keys match.").to_string(),
                1 => tr("1 match").to_string(),
                n => crate::trf!("{} matches", n),
            })
            .strong(),
        );
        ui.add_space(4.0);
        for b in found {
            job_row(ui, b);
        }
        return;
    }
    ui.label(egui::RichText::new(tr(HINT)).color(theme::TEXT_WEAK));
}

/// The side panel's heading for a key: its name, and "(clicked)" when it
/// stays shown.
fn focus_title(caps: &[Cap], id: KeyId, ctx: &Context) -> String {
    let name = key_name(caps, id, ctx);
    match id {
        KeyId::Shift | KeyId::Ctrl | KeyId::Alt => crate::trf!("{} (held)", name),
        KeyId::Key(_) => name,
    }
}

/// The mouse actions under the keyboard, narrowed by the search and the
/// chips.
fn mouse_section(ui: &mut Ui, viewer: &ShortcutViewer, select_keys: SelectKeys) {
    ui.label(egui::RichText::new(tr(MOUSE_HEADING)).strong());
    ui.separator();
    let lines: Vec<MouseLine> = mouse(select_keys)
        .into_iter()
        .filter(|l| !viewer.hidden.contains(&l.situation))
        .filter(|l| matches(&format!("{} {}", l.action, l.how), &viewer.filter))
        .collect();
    if lines.is_empty() {
        ui.label(egui::RichText::new(tr("Nothing matches.")).color(theme::TEXT_WEAK));
        return;
    }
    egui::Grid::new("mouse actions")
        .num_columns(3)
        .spacing(egui::vec2(12.0, 4.0))
        .striped(true)
        .show(ui, |ui| {
            for l in lines {
                ui.label(egui::RichText::new("●").color(l.situation.colour()))
                    .on_hover_text(l.situation.name());
                ui.label(l.action);
                ui.add(egui::Label::new(egui::RichText::new(l.how).color(theme::TEXT_WEAK)).wrap());
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    /// A context that has drawn one frame: on a Mac, writing out a
    /// shortcut needs the fonts, which load on the first frame.
    fn ready_context() -> Context {
        let ctx = Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        ctx
    }

    #[test]
    fn every_command_with_a_key_is_listed_with_it() {
        let all = bindings(SelectKeys::default());
        for command in commands::ALL {
            let Some(keys) = command.info().shortcut else {
                continue;
            };
            assert!(
                all.iter().any(|b| b.key == KeyId::Key(keys.logical_key)
                    && b.modifiers == keys.modifiers),
                "{command:?} isn't listed"
            );
        }
    }

    #[test]
    fn every_key_used_is_on_every_keyboard() {
        for layout in KeyboardLayout::ALL {
            let caps = keyboard::caps(layout);
            let placed = placed(bindings(SelectKeys::default()), layout);
            let larger = placed
                .iter()
                .filter(|b| b.action == interface_size::LARGER_NAME);
            assert_eq!(larger.count(), 1, "{layout:?}: once, wherever the plus is");
            for b in placed {
                assert!(
                    caps.iter().any(|c| c.id == Some(b.key)),
                    "{layout:?} has no key for {:?} ({})",
                    b.key,
                    b.action
                );
            }
        }
    }

    #[test]
    fn every_binding_reads_well() {
        let ctx = ready_context();
        for b in bindings(SelectKeys::default()) {
            assert!(!b.action.is_empty(), "{b:?}");
            assert!(!b.keys(&ctx).is_empty(), "{b:?}");
        }
        let hold = held(KeyId::Shift, "x", Situation::Dragging);
        assert_eq!(hold.keys(&ctx), "Hold Shift");
        for l in mouse(SelectKeys::default()) {
            assert!(!l.action.is_empty() && !l.how.is_empty());
        }
    }

    #[test]
    fn keys_fill_the_window_within_limits() {
        // A small window: too narrow for a keyboard, so the keys are listed.
        assert!(key_width(egui::vec2(400.0, 300.0)) < LEAST_KEY);
        assert!(key_width(egui::vec2(840.0, 520.0)) < LEAST_KEY);
        // A wide, short window: its height decides.
        let wide = key_width(egui::vec2(3000.0, 1000.0));
        assert_eq!(wide, (1000.0 / HEIGHT_KEYS).floor());
        // A narrow, tall one: its width decides.
        let tall = key_width(egui::vec2(1000.0, 3000.0));
        assert_eq!(
            tall,
            (1000.0 / (keyboard::SIZE.0 + DETAILS_KEYS + 1.0)).floor()
        );
        // Never bigger than the largest.
        assert_eq!(key_width(egui::vec2(9000.0, 9000.0)), LARGEST_KEY);
    }

    #[test]
    fn the_filter_matches_every_word() {
        assert!(matches("Hide the selection Shift+H", ""));
        assert!(matches("Hide the selection Shift+H", "hide"));
        assert!(matches("Hide the selection Shift+H", "SHIFT selection"));
        assert!(!matches("Hide the selection Shift+H", "show"));
    }

    fn open_window() -> egui_kittest::Harness<'static, crate::workbench::tests::State> {
        let mut harness = crate::workbench::tests::fresh();
        crate::workbench::tests::main_menu(&harness, KEYS_BUTTON).click();
        harness.run();
        harness
    }

    fn key<'h>(
        harness: &'h egui_kittest::Harness<'static, crate::workbench::tests::State>,
        label: &str,
    ) -> egui_kittest::Node<'h> {
        harness
            .get_all_by_label(Box::leak(format!("Key {label}").into_boxed_str()))
            .next()
            .unwrap_or_else(|| panic!("no key {label}"))
    }

    #[test]
    fn the_keys_button_opens_a_drawn_keyboard() {
        let mut harness = open_window();
        assert!(harness.state().workbench.shortcuts.open);
        assert!(harness.query_by_label(VIEWER_TITLE).is_some());
        key(&harness, "H");
        key(&harness, "Backspace");
        assert!(harness.query_by_label(MOUSE_HEADING).is_some());
        assert!(harness.query_by_label(HINT).is_some());
        // The button closes it again.
        crate::workbench::tests::main_menu(&harness, KEYS_BUTTON).click();
        harness.run();
        assert!(!harness.state().workbench.shortcuts.open);
    }

    #[test]
    fn esc_closes_the_keys_window_and_e_opens_no_ring_over_it() {
        // Keys that bite (decision 0126).
        let mut harness = open_window();
        harness.key_press(Key::E);
        harness.run();
        assert!(!harness.state().workbench.tool_menu.is_open());
        harness.key_press(Key::Escape);
        harness.run();
        assert!(!harness.state().workbench.shortcuts.open);
        // With the window closed, E opens the ring again.
        harness.key_press(Key::E);
        harness.run();
        assert!(harness.state().workbench.tool_menu.is_open());
    }

    #[test]
    fn clicking_a_key_keeps_its_jobs_shown() {
        let mut harness = open_window();
        key(&harness, "H").click();
        harness.run();
        assert_eq!(
            harness.state().workbench.shortcuts.pinned,
            Some(KeyId::Key(Key::H))
        );
        assert!(harness.query_by_label("Hide the selection").is_some());
        // Show everything has two keys on H: Alt + H and Ctrl + Shift + H.
        assert_eq!(harness.query_all_by_label("Show everything").count(), 2);
        assert!(
            harness
                .query_by_label_contains(viewport::Frame::All.label())
                .is_some()
        );
        // Clicking it again lets go.
        key(&harness, "H").click();
        harness.run();
        assert_eq!(harness.state().workbench.shortcuts.pinned, None);
    }

    #[test]
    fn a_modifier_shows_what_holding_it_does_and_what_it_is_held_with() {
        let mut harness = open_window();
        key(&harness, "Shift, on the left").click();
        harness.run();
        assert!(harness.query_by_label("Ten times finer").is_some());
        assert!(harness.query_by_label("Held with").is_some());
        assert!(harness.query_by_label("Hide the selection").is_some());
    }

    #[test]
    fn the_search_and_the_chips_narrow_the_jobs() {
        let mut harness = open_window();
        harness.state_mut().workbench.shortcuts.filter = "weld".into();
        harness.run();
        assert!(harness.query_by_label("Weld onto a point").is_some());
        assert!(harness.query_by_label("Hide the selection").is_none());
        // Switching off the element modes' chip hides their keys.
        harness.get_by_label(Situation::Editing.name()).click();
        harness.run();
        assert!(
            harness
                .state()
                .workbench
                .shortcuts
                .hidden
                .contains(&Situation::Editing)
        );
        assert!(harness.query_by_label("Weld onto a point").is_none());
        assert!(harness.query_by_label("No keys match.").is_some());
    }

    #[test]
    fn the_keyboard_is_guessed_from_the_language_and_a_pick_is_remembered() {
        let mut harness = crate::workbench::tests::fresh();
        harness.state_mut().workbench.set_system_language("nb-NO");
        crate::workbench::tests::main_menu(&harness, KEYS_BUTTON).click();
        harness.run();
        assert_eq!(
            harness.state().workbench.keyboard_layout(),
            KeyboardLayout::Norwegian
        );
        key(&harness, "Ø");
        assert_eq!(harness.state().workbench.viewport.options().keyboard, None);
        // Picking another keyboard draws it and remembers it.
        harness.get_by_label(LAYOUT_LABEL).click();
        harness.run();
        harness.get_by_label(KeyboardLayout::German.name()).click();
        harness.run();
        key(&harness, "Ü");
        assert_eq!(
            harness.state().workbench.viewport.options().keyboard,
            Some(KeyboardLayout::German)
        );
    }
}
