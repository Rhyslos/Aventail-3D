//! The Settings window: every app-wide preference in one place, in
//! sections (Interface, Viewport, Undo, Autosave). Opened from Edit → Settings… or
//! with `Ctrl + ,`.
//!
//! Switches you flip while working stay where you use them too (metres or
//! centimetres beside the Shape title, the navigation picker in the
//! viewport's corner, the grid button); they show the same values here.

use crate::autosave::{AutosaveSettings, COPIES, MINUTES};
use crate::dialog::{self, Dialog};
use crate::kit::{KIT_SNAP_HELP, KIT_SNAP_LABEL};
use crate::number_field::{NumberField, NumberSlider};
use crate::selecting::SelectKeys;
use crate::text::tr;
use crate::theme::{self, Accent};
use crate::tool_menu::{ToolMenuSettings, ToolMenuStyle};
use crate::transforming::SnapSettings;
use crate::undo_memory::{UndoMemory, format_bytes};
use crate::units::Units;
use crate::viewport::GridDetail;
use egui::{Key, KeyboardShortcut, Modifiers, RichText, Ui, vec2};
use tools::{NavigationSettings, Scheme};

/// Opens the Settings window.
pub const SETTINGS_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);

/// The window's title.
pub(crate) const SETTINGS_TITLE: &str = crate::text!("Settings");

/// A part of the Settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Section {
    /// How the app looks, and the units lengths are shown in.
    #[default]
    Interface,
    /// How the mouse moves the view, and the grid.
    Viewport,
    /// How much the undo history may keep.
    Undo,
    /// Backup copies made in the background.
    Autosave,
    /// How long scripts may run and how much memory they may use
    /// (decision 0305).
    Scripts,
}

impl Section {
    pub(crate) const ALL: [Section; 5] = [
        Self::Interface,
        Self::Viewport,
        Self::Undo,
        Self::Autosave,
        Self::Scripts,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Interface => tr("Interface"),
            Self::Viewport => tr("Viewport"),
            Self::Undo => tr("Undo"),
            Self::Autosave => tr("Autosave"),
            Self::Scripts => tr("Scripts"),
        }
    }
}

/// What the Settings window shows and changes: the workbench's own
/// values, borrowed for the frame.
pub(crate) struct Values<'a> {
    pub(crate) accent: &'a mut Accent,
    /// The project's units.
    pub(crate) units: &'a mut Units,
    /// The units new projects start with.
    pub(crate) new_units: &'a mut Units,
    pub(crate) navigation: &'a mut NavigationSettings,
    pub(crate) grid: &'a mut GridDetail,
    /// Whether box, lasso and brush select only what can be seen.
    pub(crate) select_visible_only: &'a mut bool,
    /// How the layouts are switched on the menu bar (decision 0265).
    pub(crate) layout_switch: &'a mut crate::viewport::LayoutSwitch,
    /// Where the scene tabs sit (decision 0266).
    pub(crate) tab_placement: &'a mut crate::viewport::TabPlacement,
    /// Whether New and Open start a new tab (decision 0266).
    pub(crate) open_in_new_tab: &'a mut bool,
    /// When a tab left for another goes to sleep (decision 0267).
    pub(crate) tab_sleep: &'a mut crate::viewport::TabSleep,
    /// Whether the paint tools sit in the left bar (decision 0213).
    pub(crate) paint_tools_left: &'a mut bool,
    /// Whether clearing the selection in an element mode goes back to the
    /// Model mode (decision 0175).
    pub(crate) leave_element_modes_when_empty: &'a mut bool,
    /// Which keys add to and take from the selection.
    pub(crate) select_keys: &'a mut SelectKeys,
    /// How moving, rotating and scaling snap.
    pub(crate) snap: &'a mut SnapSettings,
    pub(crate) undo_memory: &'a mut UndoMemory,
    /// What the undo history uses now: bytes and steps.
    pub(crate) history: (usize, usize),
    /// How backup copies are made.
    pub(crate) autosave: &'a mut AutosaveSettings,
    /// Where they go, if known.
    pub(crate) autosave_folder: Option<&'a std::path::Path>,
    /// How the tool menu (E) looks.
    pub(crate) tool_menu: &'a mut ToolMenuSettings,
    /// Whether Dissolve goes ahead across a sharp corner without asking.
    pub(crate) dissolve_without_warning: &'a mut bool,
    /// Whether the selection is drawn with high contrast (decision 0126).
    pub(crate) high_contrast: &'a mut bool,
    /// Whether the app looks for new versions (decision 0169).
    pub(crate) check_for_updates: &'a mut bool,
    /// What the last look found, if anything.
    pub(crate) update_status: Option<&'a str>,
    /// The build skipped, if any (decision 0173).
    pub(crate) skipped_update: &'a mut Option<u32>,
    /// What the viewport draws over the surfaces, and the view dice's
    /// orthographic switch (also in the viewport's Display menu).
    pub(crate) display: DisplayValues<'a>,
    /// The viewport look (decision 0230).
    pub(crate) look: LookValues<'a>,
    /// When the app keeps drawing at the screen's pace (decision 0231).
    pub(crate) steady_frames: &'a mut crate::viewport::SteadyFrames,
    /// How smooth edges are drawn (decision 0316).
    pub(crate) smoothing: &'a mut crate::viewport::Smoothing,
    /// What's set up for scripts: the limits shown here (decision 0305).
    pub(crate) scripts: &'a mut crate::script_commands::ScriptSettings,
}

/// The viewport's display switches, in Settings too (decision 0126).
/// The viewport look's choice and the person's own (decision 0230).
pub(crate) struct LookValues<'a> {
    pub(crate) choice: &'a mut crate::viewport::LookChoice,
    pub(crate) custom: &'a mut crate::viewport::SceneLook,
}

pub(crate) struct DisplayValues<'a> {
    /// Cavity off.
    pub(crate) hide_cavity: &'a mut bool,
    pub(crate) soft_corners: &'a mut bool,
    /// Hard edges not marked.
    pub(crate) hide_hard_edges: &'a mut bool,
    pub(crate) show_seams: &'a mut bool,
    pub(crate) show_normals: &'a mut bool,
    pub(crate) show_collision: &'a mut bool,
    pub(crate) show_triangles: &'a mut bool,
    pub(crate) flat_from_dice: &'a mut bool,
}

/// The switch for leaving the element modes when nothing is selected.
pub(crate) const LEAVE_WHEN_EMPTY: &str =
    crate::text!("Back to the Model mode when nothing is selected");

/// The Updates heading in Settings → Interface.
pub(crate) const UPDATES: &str = crate::text!("Updates");
/// Forgets the skipped version.
pub(crate) const ASK_AGAIN: &str = crate::text!("Ask about it again");
/// The switch for looking for new versions.
pub(crate) const CHECK_FOR_UPDATES: &str = crate::text!("Look for new versions");

/// The High contrast setting's name.
pub(crate) const HIGH_CONTRAST: &str = crate::text!("High contrast");

/// The Settings window's state.
#[derive(Debug, Clone, Default)]
pub(crate) struct SettingsWindow {
    pub(crate) open: bool,
    pub(crate) section: Section,
}

impl SettingsWindow {
    /// Draws the window, if open (decision 0087): the sections in a side
    /// list, Restore standard and Done in the footer. Changes apply at
    /// once.
    pub(crate) fn show(&mut self, ctx: &egui::Context, values: &mut Values<'_>) {
        if !self.open {
            return;
        }
        let sections: Vec<dialog::Section<'_, Section>> = Section::ALL
            .into_iter()
            .map(|section| dialog::Section {
                id: section,
                name: section.name(),
                badge: None,
                apart: false,
                label: Some(crate::trf!("Settings section: {}", section.name())),
            })
            .collect();
        let mut chosen = self.section;
        let mut done = false;
        let outcome = Dialog::new(tr(SETTINGS_TITLE), 680.0)
            .body_height(430.0)
            .show(ctx, |d| {
                d.header(true, |_| {});
                d.sections(&mut chosen, &sections, None, |ui, shown| match shown {
                    Section::Interface => interface(ui, values),
                    Section::Viewport => viewport(ui, values),
                    Section::Undo => undo(ui, values),
                    Section::Autosave => autosave(ui, values),
                    Section::Scripts => scripts(ui, values),
                });
                d.footer_with(
                    |ui| {
                        if dialog::plain_button(ui, tr("Restore standard"))
                            .on_hover_text(tr(
                                "Put every setting back as it was when the app was new (the \
                                 panel layout is kept)",
                            ))
                            .clicked()
                        {
                            restore_standard(values);
                        }
                    },
                    |ui| {
                        if dialog::main_button(ui, tr("Done"))
                            .on_hover_text(tr("Changes apply as you make them"))
                            .clicked()
                        {
                            done = true;
                        }
                    },
                );
            });
        self.section = chosen;
        let (enter, escape) = dialog::enter_or_escape(ctx);
        if outcome.closed || done || enter || escape {
            self.open = false;
        }
    }
}

/// Puts every setting back to its standard value.
fn restore_standard(values: &mut Values<'_>) {
    *values.accent = Accent::default();
    // The project's own units are part of the project, not a setting.
    *values.new_units = Units::default();
    *values.navigation = NavigationSettings::default();
    *values.grid = GridDetail::default();
    *values.layout_switch = crate::viewport::LayoutSwitch::default();
    *values.tab_placement = crate::viewport::TabPlacement::default();
    *values.open_in_new_tab = true;
    *values.tab_sleep = crate::viewport::TabSleep::default();
    *values.select_visible_only = true;
    *values.leave_element_modes_when_empty = false;
    *values.select_keys = SelectKeys::default();
    *values.snap = SnapSettings::default();
    *values.undo_memory = UndoMemory::default();
    *values.autosave = AutosaveSettings::default();
    *values.tool_menu = ToolMenuSettings::default();
    *values.dissolve_without_warning = false;
    *values.high_contrast = false;
    *values.check_for_updates = true;
    *values.skipped_update = None;
    // The person's own colours are kept for when they choose Custom again.
    *values.look.choice = crate::viewport::LookChoice::default();
    *values.steady_frames = crate::viewport::SteadyFrames::default();
    *values.smoothing = crate::viewport::Smoothing::default();
    // Only the limits: the palette, keys and settings are the person's own.
    let standard = crate::script_commands::ScriptSettings::default();
    values.scripts.time_seconds = standard.time_seconds;
    values.scripts.memory_mb = standard.memory_mb;
}

/// The Scripts section's time limit's name.
pub(crate) const SCRIPT_TIME_LABEL: &str = crate::text!("Time limit");
/// The Scripts section's memory limit's name.
pub(crate) const SCRIPT_MEMORY_LABEL: &str = crate::text!("Memory limit");

fn scripts(ui: &mut Ui, values: &mut Values<'_>) {
    use crate::script_commands::{MEMORY_RANGE, TIME_RANGE};
    heading(ui, tr("Limits for each run"));
    explain(
        ui,
        tr(
            "A script that runs past its time, or uses more memory than this, is stopped with a          message, and nothing it did is kept. That keeps a script with an endless loop from          holding up your work. Raise them for a script that does a lot of work on heavy shapes.",
        ),
    );
    let settings = &mut *values.scripts;
    dialog::row(ui, tr(SCRIPT_TIME_LABEL), |ui| {
        let response = ui.add(
            NumberField::new(&mut settings.time_seconds)
                .range(TIME_RANGE)
                .speed(0.5)
                .custom_formatter(|n, _| {
                    let n = n as u32;
                    if n >= 60 && n.is_multiple_of(60) {
                        crate::trf!("{} min", n / 60)
                    } else {
                        crate::trf!("{} s", n)
                    }
                })
                .custom_parser(parse_seconds),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr(SCRIPT_TIME_LABEL))
        });
        response.on_hover_text(tr(
            "From 1 second to 10 minutes. Type 90 for 90 seconds, or 2 min.",
        ));
    });
    dialog::row(ui, tr(SCRIPT_MEMORY_LABEL), |ui| {
        let response = ui.add(
            NumberField::new(&mut settings.memory_mb)
                .range(MEMORY_RANGE)
                .speed(4.0)
                .suffix(tr(" MB")),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr(SCRIPT_MEMORY_LABEL))
        });
        response.on_hover_text(tr("From 32 MB to 2,048 MB (2 GB)."));
    });
    ui.add_space(6.0);
    explain(
        ui,
        tr(
            "Scripts' commands, their keys and their places on the command palette are in          Scripts → Script manager….",
        ),
    );
}

/// Seconds typed as `90`, `90 s`, `2 min` or `2m`.
pub(crate) fn parse_seconds(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let (number, minutes) = match text.strip_suffix(r"min").or_else(|| text.strip_suffix('m')) {
        Some(number) => (number, true),
        None => (text.strip_suffix('s').unwrap_or(&text), false),
    };
    let n = crate::number_field::read(number)?;
    let n = if minutes { n * 60.0 } else { n };
    n.is_finite().then_some(n)
}

/// A heading for a group of settings.
fn heading(ui: &mut Ui, text: &str) {
    dialog::heading(ui, text);
}

/// A short explanation under a heading.
fn explain(ui: &mut Ui, text: &str) {
    dialog::help(ui, text);
    ui.add_space(2.0);
}

fn interface(ui: &mut Ui, values: &mut Values<'_>) {
    heading(ui, tr("Accent colour"));
    explain(
        ui,
        tr(
            "The one colour that marks what's active: the current mode, the chosen option, \
         the selection.",
        ),
    );
    for accent in Accent::ALL {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (swatch, _) = ui.allocate_exact_size(vec2(16.0, 10.0), egui::Sense::hover());
            ui.painter().rect_filled(swatch, 3.0, accent.colors().fill);
            if ui.radio(*values.accent == accent, accent.name()).clicked() {
                *values.accent = accent;
            }
        });
    }
    ui.add_space(8.0);
    layouts(ui, values);
    ui.add_space(8.0);
    projects(ui, values);
    ui.add_space(8.0);
    heading(ui, tr("Seeing the selection"));
    explain(
        ui,
        tr(
            "The selection is always drawn larger and brighter than anything else. High contrast \
         makes it larger still, with a dark rim, so it stands out on any colour.",
        ),
    );
    ui.checkbox(values.high_contrast, tr(HIGH_CONTRAST))
        .on_hover_text(tr(
            "Selected and hovered points, edges and polygons drawn larger with a dark rim, in \
             the viewport and the UV Editor",
        ));
    ui.add_space(8.0);
    heading(ui, tr("Units"));
    explain(
        ui,
        tr(
            "How sizes are shown and typed. Each project keeps its own, saved with it; \
         only the display changes, never the shapes. Also switched in the Attributes \
         panel's Units menu.",
        ),
    );
    let choices: Vec<(Units, String)> = Units::ALL
        .into_iter()
        .map(|u| (u, format!("{} ({})", u.name(), u.symbol())))
        .collect();
    let named: Vec<(Units, &str, &str)> = choices
        .iter()
        .map(|(u, name)| {
            (
                *u,
                name.as_str(),
                tr("Changing them is a step Ctrl + Z can take back"),
            )
        })
        .collect();
    dialog::row(ui, tr("This project"), |ui| {
        dialog::segmented(ui, values.units, &named);
    });
    let new_named: Vec<(Units, &str, &str)> = Units::ALL
        .into_iter()
        .map(|u| (u, u.name(), tr("The units a new project starts with")))
        .collect();
    dialog::row(ui, tr("New projects"), |ui| {
        dialog::segmented(ui, values.new_units, &new_named);
    });
    ui.add_space(8.0);
    heading(ui, tr("Warnings"));
    explain(
        ui,
        tr(
            "Questions asked before an edit that is easy to get wrong. Each can also be \
         switched off from the question itself.",
        ),
    );
    let mut warn = !*values.dissolve_without_warning;
    if ui
        .checkbox(&mut warn, tr("Ask before dissolving across a sharp corner"))
        .on_hover_text(tr(
            "Dissolving where polygons meet at more than 30° makes one bent polygon, which \
             shades badly. Delete is usually what's wanted there.",
        ))
        .changed()
    {
        *values.dissolve_without_warning = !warn;
    }
    ui.add_space(8.0);
    heading(ui, tr(UPDATES));
    explain(
        ui,
        tr(
            "An installed copy looks for a new version when it starts and every few hours, \
         downloads it while you work, and asks before it restarts. Nothing is sent but the \
         question to GitHub.",
        ),
    );
    ui.checkbox(values.check_for_updates, tr(CHECK_FOR_UPDATES))
        .on_hover_text(tr(
            "Off, the app never looks for new versions; download them from the project's \
             Releases page instead",
        ));
    if let Some(status) = values.update_status {
        dialog::help(ui, status);
    }
    if let Some(build) = *values.skipped_update {
        ui.horizontal(|ui| {
            dialog::help(ui, crate::trf!("Build {} is skipped.", build));
            if ui
                .small_button(tr(ASK_AGAIN))
                .on_hover_text(tr("Offer this version again the next time the app starts"))
                .clicked()
            {
                *values.skipped_update = None;
            }
        });
    }
    dialog::divider(ui);
    radial_menu(ui, values);
}

/// The Interface page's Layouts section (decision 0265): buttons with
/// pictures or the small tabs. Help has a temporary quick switch too.
fn layouts(ui: &mut Ui, values: &mut Values<'_>) {
    heading(ui, tr(LAYOUTS_HEADING));
    explain(
        ui,
        tr(
            "How the layouts (Standard, UV Edit, Paint, Material) are shown on the right of the \
         menu bar.",
        ),
    );
    let choices: Vec<(crate::viewport::LayoutSwitch, &str, &str)> =
        crate::viewport::LayoutSwitch::ALL
            .into_iter()
            .map(|c| (c, c.label(), c.explanation()))
            .collect();
    dialog::segmented(ui, values.layout_switch, &choices);
}

/// The Interface page's Projects section (decision 0266): where the scene
/// tabs sit, and whether New and Open start a new tab.
fn projects(ui: &mut Ui, values: &mut Values<'_>) {
    heading(ui, tr(PROJECTS_HEADING));
    explain(
        ui,
        tr(
            "Each project open in the window has a tab: click one to switch, drag it to \
         reorder, middle-click or × to close it, + for a new one.",
        ),
    );
    let choices: Vec<(crate::viewport::TabPlacement, &str, &str)> =
        crate::viewport::TabPlacement::ALL
            .into_iter()
            .map(|c| (c, c.label(), c.explanation()))
            .collect();
    dialog::row(ui, tr("Tabs"), |ui| {
        dialog::segmented(ui, values.tab_placement, &choices);
    });
    ui.checkbox(values.open_in_new_tab, tr(OPEN_IN_NEW_TAB))
        .on_hover_text(tr(
            "On, File → New and Open start a new tab (or use the tab in use while its project \
             is empty and untouched). Off, they replace the project in the tab in use, asking \
             to save it first.",
        ));
    explain(
        ui,
        tr(
            "A tab you leave goes to sleep: what is costly to keep ready (its shapes and \
             textures on the graphics card, worked-out pictures) is let go of, and everything \
             else is kept, unsaved changes included. Using it again wakes it as you left it. \
             When the computer runs low on memory, tabs sleep at once (unless this is Never).",
        ),
    );
    dialog::row(ui, tr(TABS_SLEEP), |ui| {
        let chosen = *values.tab_sleep;
        dialog::drop_down(ui, tr(TABS_SLEEP), chosen.label(), "", 200.0, |ui| {
            for choice in crate::viewport::TabSleep::ALL {
                if dialog::drop_down_entry(ui, choice == chosen, choice.label(), "")
                    .on_hover_text(choice.explanation())
                    .clicked()
                {
                    *values.tab_sleep = choice;
                    ui.close();
                }
            }
        })
        .on_hover_text(chosen.explanation());
    });
}

/// The row choosing when tabs sleep (decision 0267).
pub(crate) const TABS_SLEEP: &str = crate::text!("Tabs sleep");

/// The heading of the scene tabs' settings (decision 0266).
pub(crate) const PROJECTS_HEADING: &str = crate::text!("Projects");

/// The switch for New and Open starting a new tab (decision 0266).
pub(crate) const OPEN_IN_NEW_TAB: &str = crate::text!("New and Open start a new tab");

/// The heading of the layout switch's choices (decision 0265).
pub(crate) const LAYOUTS_HEADING: &str = crate::text!("Layouts");

/// The Interface page's Radial menu section: how the tool menu (E) looks
/// and opens.
fn radial_menu(ui: &mut Ui, values: &mut Values<'_>) {
    dialog::heading(ui, tr("Radial menu"));
    explain(
        ui,
        tr(
            "Press E for the tools of what you're working on. Every look holds the same \
         tools in the same places.",
        ),
    );
    ui.label(RichText::new(tr("Look")).color(theme::TEXT_WEAK));
    for style in ToolMenuStyle::ALL {
        if ui
            .radio(values.tool_menu.style == style, style.name())
            .on_hover_text(style.description())
            .clicked()
        {
            values.tool_menu.style = style;
        }
    }
    ui.add_space(4.0);
    ui.checkbox(
        &mut values.tool_menu.show_keys,
        tr("Show keys around the ring"),
    )
    .on_hover_text(tr("On: each tool's key sits just outside its button.\n\
             Off: the key shows in the middle, with the name of the tool you point at."));
    ui.checkbox(&mut values.tool_menu.tap_to_open, tr("Tap E to open"))
        .on_hover_text(tr(
            "On: a tap opens the menu and keeps it open; tap E again to step through it, \
             and Enter or Space to use a tool. Easier if holding a key is hard.\n\
             Off: the menu shows only while you hold E; let go over a tool to use it.",
        ));
    ui.add_space(8.0);
    dialog::heading(ui, tr("Quad menu"));
    explain(
        ui,
        tr(
            "A right-click in the viewport opens four short lists around the mouse: what to show \
         and hide, the modes, undo and edit layers, and the tools of what you're working on. \
         A right-click that ends a drag, or a right drag that turns the view, never opens it.",
        ),
    );
    ui.checkbox(&mut values.tool_menu.quad_menu, tr(QUAD_MENU_SWITCH))
        .on_hover_text(tr(
            "Off as standard: right-clicks in the viewport then do nothing",
        ));
    ui.add_space(8.0);
    dialog::heading(ui, tr("Paint tools"));
    explain(
        ui,
        tr(
            "In Paint mode the paint tools (brush, eraser, projection, polygon fill, smudge, \
         clone) float along the bottom of the viewport, and in Sculpt mode the sculpt tools. \
         Tick this to have them in the left bar instead, so nothing floats over the view.",
        ),
    );
    ui.checkbox(values.paint_tools_left, tr(PAINT_TOOLS_LEFT_SWITCH));
}

/// The Settings switch for the paint tools' place (decision 0213).
pub(crate) const PAINT_TOOLS_LEFT_SWITCH: &str = crate::text!("Paint tools in the left bar");

/// The Settings switch for the quad menu (decision 0094).
pub(crate) const QUAD_MENU_SWITCH: &str = crate::text!("Right-click opens the quad menu");

/// The heading of the steady frame rate's choices (decision 0231).
pub(crate) const STEADY_HEADING: &str = crate::text!("Steady frame rate");

/// The heading of the smoothing choices (decision 0316).
pub(crate) const SMOOTHING_HEADING: &str = crate::text!("Smoothing");

/// The heading of the viewport look's settings (decision 0230).
pub(crate) const LOOK_HEADING: &str = crate::text!("Look");

fn viewport(ui: &mut Ui, values: &mut Values<'_>) {
    look(ui, &mut values.look);
    ui.add_space(8.0);
    heading(ui, tr(SMOOTHING_HEADING));
    explain(
        ui,
        tr(
            "How smooth the outlines of shapes are drawn. Turn it off if the view feels slow on \
             this computer.",
        ),
    );
    for choice in crate::viewport::Smoothing::ALL {
        if ui
            .radio(*values.smoothing == choice, choice.label())
            .on_hover_text(choice.explanation())
            .clicked()
        {
            *values.smoothing = choice;
        }
    }
    ui.add_space(8.0);
    heading(ui, tr(STEADY_HEADING));
    explain(
        ui,
        tr(
            "Some screens with a variable refresh rate (FreeSync, G-Sync) flicker when the app \
             draws unevenly. Drawing at the screen's own steady pace stops it.",
        ),
    );
    for choice in crate::viewport::SteadyFrames::ALL {
        if ui
            .radio(*values.steady_frames == choice, choice.label())
            .on_hover_text(choice.explanation())
            .clicked()
        {
            *values.steady_frames = choice;
        }
    }
    ui.add_space(8.0);
    heading(ui, tr("Navigation controls"));
    explain(
        ui,
        tr(
            "How the mouse moves the view. Also chosen from the button in the viewport's \
         bottom-right corner.",
        ),
    );
    for scheme in Scheme::ALL {
        if ui
            .radio(values.navigation.scheme == scheme, scheme.name())
            .on_hover_text(scheme.summary())
            .clicked()
        {
            values.navigation.scheme = scheme;
        }
    }
    ui.add_space(4.0);
    ui.checkbox(
        &mut values.navigation.alt_everywhere,
        tr("Alt + mouse works in every scheme"),
    );
    ui.checkbox(
        &mut values.navigation.around_cursor,
        tr("Orbit and zoom around the point under the mouse"),
    );
    ui.checkbox(
        &mut values.navigation.invert_orbit,
        tr("Invert orbit direction"),
    );
    ui.checkbox(
        &mut values.navigation.show_pivot,
        tr(crate::viewport::chrome::SHOW_PIVOT_LABEL),
    )
    .on_hover_text(tr(crate::viewport::chrome::SHOW_PIVOT_HELP));
    ui.add_space(8.0);
    heading(ui, tr("Grid lines"));
    explain(
        ui,
        tr("Also stepped through with the grid button on the left palette."),
    );
    for level in GridDetail::ALL {
        if ui
            .radio(*values.grid == level, level.label())
            .on_hover_text(level.explanation())
            .clicked()
        {
            *values.grid = level;
        }
    }
    ui.add_space(8.0);
    heading(ui, tr("Viewport display"));
    explain(
        ui,
        tr("What the viewport draws over your shapes. Also in the viewport's Display menu."),
    );
    let display = &mut values.display;
    let mut cavity = !*display.hide_cavity;
    if ui
        .checkbox(&mut cavity, tr(crate::viewport::chrome::CAVITY_ENTRY))
        .on_hover_text(tr(crate::viewport::chrome::CAVITY_EXPLANATION))
        .changed()
    {
        *display.hide_cavity = !cavity;
    }
    ui.checkbox(
        display.soft_corners,
        tr(crate::viewport::chrome::SOFT_CORNERS_ENTRY),
    )
    .on_hover_text(tr(crate::viewport::chrome::SOFT_CORNERS_EXPLANATION));
    let mut hard = !*display.hide_hard_edges;
    if ui
        .checkbox(&mut hard, tr(crate::viewport::chrome::HARD_EDGES_ENTRY))
        .changed()
    {
        *display.hide_hard_edges = !hard;
    }
    ui.checkbox(display.show_seams, tr(crate::viewport::chrome::SEAMS_ENTRY));
    ui.checkbox(
        display.show_normals,
        tr(crate::viewport::chrome::NORMALS_ENTRY),
    );
    ui.checkbox(
        display.show_collision,
        tr(crate::viewport::chrome::COLLISION_ENTRY),
    )
    .on_hover_text(tr(crate::viewport::chrome::COLLISION_HELP));
    ui.checkbox(
        display.show_triangles,
        tr(crate::viewport::chrome::TRIANGLES_ENTRY),
    )
    .on_hover_text(tr(crate::viewport::chrome::TRIANGLES_HELP));
    ui.checkbox(
        display.flat_from_dice,
        tr(crate::viewport::chrome::FLAT_FROM_DICE_ENTRY),
    );
    ui.add_space(8.0);
    heading(ui, tr("Selecting"));
    explain(
        ui,
        tr("Also switched with the button above the grid button on the left palette."),
    );
    ui.checkbox(values.select_visible_only, tr("Select only visible"))
        .on_hover_text(tr(crate::workbench::VISIBLE_ONLY_HELP));
    ui.checkbox(values.leave_element_modes_when_empty, tr(LEAVE_WHEN_EMPTY))
        .on_hover_text(tr(
            "Off (standard): with nothing selected in the Points, Edges or Polygons mode, click \
             a shape to select it and carry on in the mode. On: selecting nothing there goes \
             back to the Model mode, where a click selects a shape.",
        ));
    ui.add_space(4.0);
    explain(
        ui,
        tr(
            "Selection keys: which key adds to the selection and which takes away, \
         for clicks, boxes, lassos, the brush and double-clicks alike. A plain \
         click or drag always starts a new selection; Alt + double-click selects a ring.",
        ),
    );
    for keys in SelectKeys::ALL {
        if ui
            .radio(*values.select_keys == keys, keys.name())
            .on_hover_text(keys.summary())
            .clicked()
        {
            *values.select_keys = keys;
        }
    }
    explain(ui, values.select_keys.summary());
    ui.add_space(8.0);
    heading(ui, tr("Snapping"));
    explain(
        ui,
        tr(
            "While moving, rotating and scaling. The snapping button on the top palette \
         turns it on and off.",
        ),
    );
    let snap = &mut *values.snap;
    ui.checkbox(&mut snap.on, tr("Snapping on"));
    ui.checkbox(
        &mut snap.ctrl_flips,
        tr("Holding Ctrl while dragging flips snapping for that drag"),
    )
    .on_hover_text(tr("Off: only the button turns snapping on and off."));
    ui.label(tr("Moves snap to:"));
    ui.horizontal(|ui| {
        ui.checkbox(&mut snap.points, tr("Points"));
        ui.checkbox(&mut snap.edges, tr("Edges"));
        ui.checkbox(&mut snap.polygons, tr("Polygons"));
        ui.checkbox(&mut snap.grid, tr("Grid lines"))
            .on_hover_text(tr(
                "The lines shown: every 1 m, 50 cm or 10 cm, as the grid button is set.",
            ));
    });
    ui.checkbox(&mut snap.kit_grid, tr(KIT_SNAP_LABEL))
        .on_hover_text(tr(KIT_SNAP_HELP));
    ui.horizontal(|ui| {
        ui.label(tr("Turns snap every"));
        ui.add(
            NumberField::new(&mut snap.angle)
                .range(1.0..=90.0)
                .speed(0.5)
                .suffix("°"),
        );
        ui.label(tr("and scaling every"));
        let mut percent = snap.scale * 100.0;
        if ui
            .add(
                NumberField::new(&mut percent)
                    .range(1.0..=100.0)
                    .speed(0.5)
                    .suffix("%"),
            )
            .changed()
        {
            snap.scale = percent / 100.0;
        }
    });
}

fn undo(ui: &mut Ui, values: &mut Values<'_>) {
    heading(ui, tr("Undo memory"));
    explain(
        ui,
        tr(
            "Undo keeps steps until they fill this much memory, then forgets the oldest first. \
         There is no limit on the number of steps, and the newest step is always kept.",
        ),
    );
    let (bytes, steps) = values.history;
    ui.label(crate::trf!(
        "In use: {} of {} ({} {})",
        format_bytes(bytes),
        values.undo_memory.short(),
        steps,
        if steps == 1 { tr("step") } else { tr("steps") }
    ));
    ui.add_space(4.0);
    for choice in UndoMemory::ALL {
        if ui
            .radio(*values.undo_memory == choice, choice.label())
            .on_hover_text(choice.explanation())
            .clicked()
        {
            *values.undo_memory = choice;
        }
    }
}

fn autosave(ui: &mut Ui, values: &mut Values<'_>) {
    heading(ui, tr("Backup copies"));
    explain(
        ui,
        tr(
            "While you work, the app saves a backup copy of your scene in the background, only \
         when something changed. If the app ever closes without saving, it offers the copies \
         the next time it starts. They never replace your project file: saving does that.",
        ),
    );
    let settings = &mut *values.autosave;
    ui.checkbox(&mut settings.on, tr("Save backup copies in the background"));
    ui.add_enabled_ui(settings.on, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Every"));
            let unit = if settings.minutes == 1 {
                tr(" minute")
            } else {
                tr(" minutes")
            };
            ui.add(
                NumberField::new(&mut settings.minutes)
                    .range(MINUTES)
                    .speed(0.2)
                    .suffix(unit),
            )
            .on_hover_text(tr("Counted from the first change since the last copy."));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Keep the newest"));
            let unit = if settings.copies == 1 {
                tr(" copy")
            } else {
                tr(" copies")
            };
            ui.add(
                NumberField::new(&mut settings.copies)
                    .range(COPIES)
                    .speed(0.2)
                    .suffix(unit),
            )
            .on_hover_text(tr(
                "More copies let you go further back after a crash. A heavy scene takes \
                 tens of MB per copy.",
            ));
        });
    });
    ui.add_space(8.0);
    heading(ui, tr("Where they go"));
    match values.autosave_folder {
        Some(folder) => {
            explain(
                ui,
                tr(
                    "The app's own folder, so your project folders stay tidy. Copies are deleted \
                 when the app closes normally.",
                ),
            );
            ui.add(
                egui::Label::new(RichText::new(folder.display().to_string()).monospace())
                    .selectable(true),
            );
        }
        None => {
            explain(
                ui,
                tr("No folder for backup copies could be found on this computer."),
            );
        }
    }
}

/// The viewport look (decision 0230): Default, Studio, Dusk, Classic or the
/// person's own colours and lights.
fn look(ui: &mut Ui, values: &mut LookValues<'_>) {
    use crate::viewport::{LookChoice, SceneLook};
    heading(ui, tr(LOOK_HEADING));
    explain(
        ui,
        tr(
            "How the viewport draws the scene: its backdrop, grid and light. The layout stays the same.",
        ),
    );
    for choice in LookChoice::ALL {
        if ui
            .radio(*values.choice == choice, choice.label())
            .on_hover_text(choice.explanation())
            .clicked()
        {
            *values.choice = choice;
        }
    }
    if *values.choice != LookChoice::Custom {
        return;
    }
    let custom = &mut *values.custom;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(tr("Start from"));
        for (name, look) in [
            (LookChoice::Standard, SceneLook::STANDARD),
            (LookChoice::Studio, SceneLook::STUDIO),
            (LookChoice::Dusk, SceneLook::DUSK),
            (LookChoice::Classic, SceneLook::CLASSIC),
        ] {
            if ui
                .button(name.label())
                .on_hover_text(tr(
                    "Copy that look's colours and lights here, to change them",
                ))
                .clicked()
            {
                *custom = look;
            }
        }
    });
    egui::Grid::new("custom_look")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 6.0))
        .show(ui, |ui| {
            for (name, colour) in [
                (tr("Backdrop at the top"), &mut custom.top),
                (tr("Backdrop at the horizon"), &mut custom.horizon),
                (tr("Backdrop at the bottom"), &mut custom.bottom),
                (tr("Grid colour"), &mut custom.grid),
            ] {
                ui.label(name);
                let response = crate::number_field::colour_button(ui, colour);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, name)
                });
                ui.end_row();
            }
            ui.label(tr("Horizon line"));
            ui.checkbox(&mut custom.horizon_line, "").on_hover_text(tr(
                "A line where the sky meets the ground; without it the backdrop is one \
                     smooth gradient",
            ));
            ui.end_row();
            for (name, value, high, help) in [
                (
                    tr("Grid strength"),
                    &mut custom.grid_strength,
                    4.0,
                    tr("How strongly the grid is drawn: 1 is the Classic look's"),
                ),
                (
                    tr("Light from above"),
                    &mut custom.main_light,
                    2.0,
                    tr("The key light, from the front, above and left: shapes show their form"),
                ),
                (
                    tr("Light from the camera"),
                    &mut custom.camera_light,
                    2.0,
                    tr("Light from where you look: fronts read bright and flat"),
                ),
                (
                    tr("Shine"),
                    &mut custom.shine,
                    1.0,
                    tr("A soft highlight where the light reflects towards you"),
                ),
                (
                    tr("Warm light, cool shade"),
                    &mut custom.warmth,
                    1.0,
                    tr("0 for white light; towards 1 the light warms and the shade turns blue"),
                ),
            ] {
                ui.label(name).on_hover_text(help);
                let response = ui.add(NumberSlider::new(value, 0.0..=high).max_decimals(2));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, name)
                });
                ui.end_row();
            }
            ui.label(tr("Soft shadows"));
            ui.checkbox(&mut custom.shadows, "")
                .on_hover_text(tr("A soft shadow on the ground under each object"));
            ui.end_row();
        });
}
