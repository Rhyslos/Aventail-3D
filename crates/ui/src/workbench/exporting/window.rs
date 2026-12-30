//! The Export window's contents: what the export is made for, the general
//! settings, the custom settings, and the game project it can export
//! straight into.

use super::{
    Counting, EXPORT_TITLE, ExportChoice, ExportSection, SECTIONS_NOTE, TargetRequest, plural,
    thousands,
};
use crate::dialog::{self, Badge, Dialog, Section};
use crate::focus::{When, WhyNot};
use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme;
use crate::workbench::{Workbench, WorkbenchAction, file_name};
use egui::{RichText, Ui};
use fileio::engine::Engine;
use fileio::export::{
    ExportFormat, ExportOptions, ExportPreset, ExportSummary, ExportWhat, FileUnits, UpAxis,
};
use std::path::{Path, PathBuf};

impl Workbench {
    /// Draws the Export window, if open
    /// ([decision 0087](../../../../../docs/decisions/0087-one-look-for-every-window.md)):
    /// Made for in the title bar, a side list of sections (General and
    /// Game project; Materials, Mesh, Rig and Animations join it with
    /// their features), and Export… in the footer.
    pub(in crate::workbench) fn export_window(
        &mut self,
        ctx: &egui::Context,
        actions: &mut Vec<WorkbenchAction>,
    ) {
        if !self.exporting.open {
            return;
        }
        let mut choice = self.exporting.choice;
        // Until the person sets it, Levels of detail is on when anything
        // going out has levels made.
        choice.lod_levels = self.levels_go_out(choice, choice.what);
        let collision = super::goes_out::collision_line(
            &self.document,
            choice.what,
            choice.preset == Some(ExportPreset::Godot),
        );
        let mut section = self.exporting.section;
        let selected = !self.document.selection().is_empty();
        // An STL file (decision 0298) has no textures, but a print check.
        // Until the numbers are in, the window says it is counting.
        let (counted, known) = self.counted(ctx);
        let stl = choice.format == ExportFormat::Stl;
        let print = stl.then_some(counted.print);
        let textures = counted.textures;
        let summary = match known {
            Counting::Done => Ok(counted.summary),
            how => Err(how),
        };
        let merge_failed = self.exporting.merge_failed.clone();
        let mut unmerged = false;
        // Graph materials going out (decision 0262): what to know first.
        let mut materials: Vec<String> = Vec::new();
        for t in &textures {
            if !materials.contains(&t.material) {
                materials.push(t.material.clone());
            }
        }
        let graph_checks = self.graph_export_checks(&materials);
        let target = self.document.scene().export_target().cloned();
        let engine = self.detected_engine();
        let into = self.target_request(None);
        let fallback = self.fallback_preset();
        let nothing = summary.is_ok_and(|s| s.objects == 0);
        let mut go = false;
        let mut cancel = false;
        let mut bake = false;
        let mut target_change: Option<Option<scene::ExportTarget>> = None;
        let mut choose_folder = false;
        let mut go_to_game_project = false;
        let sections = [
            Section {
                id: ExportSection::General,
                name: tr("General"),
                badge: None,
                apart: false,
                label: None,
            },
            Section {
                id: ExportSection::GameProject,
                name: tr("Game project"),
                badge: Some(match &target {
                    Some(t) if t.on_save => Badge::On,
                    _ => Badge::Off,
                }),
                apart: true,
                label: None,
            },
        ];
        let outcome = Dialog::new(tr(EXPORT_TITLE), 700.0)
            .body_height(490.0)
            .show(ctx, |d| {
                d.header(true, |ui| {
                    ui.label(RichText::new(tr("Made for")).color(theme::TEXT_WEAK));
                    made_for(ui, &mut choice);
                });
                d.sections(
                    &mut section,
                    &sections,
                    Some(tr(SECTIONS_NOTE)),
                    |ui, shown| match shown {
                        ExportSection::General if print.is_some() => {
                            if let Some(check) = &print {
                                super::printing::printing(
                                    ui,
                                    &mut choice,
                                    selected,
                                    (summary, check),
                                    merge_failed.as_ref().map(|(why, _)| why.as_str()),
                                    &mut unmerged,
                                );
                            }
                        }
                        ExportSection::General => {
                            let open_game_project = general(
                                ui,
                                &mut choice,
                                selected,
                                (summary, &collision, &textures, &graph_checks),
                                GameProjectView {
                                    target: target.as_ref(),
                                    engine: engine.as_ref(),
                                    into: into.as_ref(),
                                },
                                &mut bake,
                            );
                            go_to_game_project |= open_game_project;
                        }
                        ExportSection::GameProject => game_project(
                            ui,
                            target.as_ref(),
                            engine.as_ref(),
                            fallback,
                            &mut target_change,
                            &mut choose_folder,
                        ),
                    },
                );
                d.footer(
                    nothing.then_some(tr("Nothing to export: nothing shown is a shape.")),
                    |ui| {
                        let response = ui.show_when(
                            !nothing,
                            tr("Nothing goes out: tick something to export first"),
                            |ui| dialog::main_button(ui, tr("Export…")),
                        );
                        if response.inner.clicked() {
                            go = true;
                        }
                        if dialog::plain_button(ui, tr("Cancel")).clicked() {
                            cancel = true;
                        }
                    },
                );
            });
        if go_to_game_project {
            section = ExportSection::GameProject;
        }
        let (enter, escape) = dialog::enter_or_escape(ctx);
        if enter && !nothing {
            go = true;
        }
        if outcome.closed || escape {
            cancel = true;
        }
        if unmerged && let Some((_, request)) = &merge_failed {
            self.exporting.open = false;
            self.exporting.merge_failed = None;
            actions.push(WorkbenchAction::Export(Box::new(request.clone())));
            return;
        }
        if !selected && choice.what == ExportWhat::Selected {
            choice.what = ExportWhat::Everything;
        }
        // Changing a setting by hand leaves the preset.
        if let Some(preset) = choice.preset
            && !choice.follows(preset)
        {
            choice.preset = None;
        }
        self.exporting.choice = choice;
        self.exporting.section = section;
        if bake {
            self.baking.open = true;
        }
        if let Some(change) = target_change {
            self.run_target(change);
        }
        if choose_folder {
            let start = target
                .as_ref()
                .map(|t| PathBuf::from(&t.folder))
                .or_else(|| {
                    self.file
                        .path
                        .as_deref()
                        .and_then(Path::parent)
                        .map(Path::to_path_buf)
                });
            actions.push(WorkbenchAction::ChooseExportFolder { start });
        }
        if cancel {
            self.exporting.open = false;
            self.exporting.merge_failed = None;
        }
        if go {
            self.exporting.open = false;
            self.exporting.merge_failed = None;
            actions.push(self.export_action(choice, None));
        }
    }
}

/// The Made for drop-down in the Export window's title bar: each preset,
/// with its kind of file on the right, then Custom settings.
pub(super) fn made_for(ui: &mut Ui, choice: &mut ExportChoice) {
    let (name, hint) = match choice.preset {
        Some(preset) => (preset.name(), preset.settings().format.name()),
        None => (tr(CUSTOM_SETTINGS), choice.format.name()),
    };
    let response = dialog::drop_down(ui, tr("Made for"), name, hint, 230.0, |ui| {
        for preset in ExportPreset::ALL {
            if dialog::drop_down_entry(
                ui,
                choice.preset == Some(preset),
                preset.name(),
                preset.settings().format.name(),
            )
            .on_hover_text(preset.description())
            .clicked()
            {
                *choice = choice.with_preset(preset);
            }
        }
        ui.separator();
        if dialog::drop_down_entry(
            ui,
            choice.preset.is_none(),
            tr(CUSTOM_SETTINGS),
            tr("any program"),
        )
        .on_hover_text(tr("Pick the kind of file and how it's set up yourself"))
        .clicked()
        {
            choice.preset = None;
        }
    });
    response.on_hover_text(tr(
        "Where the file is going: this picks the right settings for it",
    ));
}

/// The name of the Made for choice without a preset.
pub(crate) const CUSTOM_SETTINGS: &str = crate::text!("Custom settings");

/// What the General section shows about the game project folder.
struct GameProjectView<'a> {
    target: Option<&'a scene::ExportTarget>,
    engine: Option<&'a (Engine, PathBuf)>,
    into: Option<&'a TargetRequest>,
}

/// The Objects row: everything shown, or the selection.
pub(super) fn objects_row(ui: &mut Ui, choice: &mut ExportChoice, selected: bool) {
    dialog::row(ui, tr("Objects"), |ui| {
        let selected_help = if selected {
            tr("The selected objects, with what's inside them")
        } else {
            tr("Select some objects first")
        };
        dialog::segmented(
            ui,
            &mut choice.what,
            &[
                (
                    ExportWhat::Everything,
                    tr("Everything shown"),
                    tr("Every object you can see in the viewport"),
                ),
                (ExportWhat::Selected, tr("Selected only"), selected_help),
            ],
        );
    });
}

/// The Export window's General section: what goes out, the file's
/// settings, a word on the game project folder, and the numbers. Gives
/// back whether "Game project" was clicked to go there.
fn general(
    ui: &mut Ui,
    choice: &mut ExportChoice,
    selected: bool,
    (summary, collision, textures, graph_checks): (
        Result<ExportSummary, Counting>,
        &str,
        &[fileio::export::TextureReport],
        &[String],
    ),
    game: GameProjectView<'_>,
    bake: &mut bool,
) -> bool {
    dialog::heading(ui, tr("General"));
    dialog::help(
        ui,
        match choice.preset {
            Some(preset) => format!("{}: {}.", preset.name(), preset.description()),
            None => tr("Any program: pick the kind of file and how it's set up below.").to_string(),
        },
    );
    ui.add_space(4.0);
    objects_row(ui, choice, selected);
    dialog::row(ui, tr("Includes"), |ui| {
        ui.add_enabled_ui(false, |ui| {
            dialog::chip(ui, &mut true, tr("Mesh"));
            dialog::chip(ui, &mut true, tr("Materials"));
        })
        .response
        .greyed_because(tr(
            "Shapes and their materials always go out. Skeletons and animations will be \
             listed here once the app has them, to leave out when you don't need them.",
        ));
        let levels = dialog::chip(ui, &mut choice.lod_levels, tr("Levels of detail"));
        if levels.changed() {
            // Set by hand: kept from now on, instead of following the scene.
            choice.lod_chosen = true;
        }
        levels.on_hover_text(tr(
            "Each object's levels of detail (the Levels panel, Window → Levels) go out beside it \
             as meshes of their own, named like Rock_LOD1, with the distances they show from. \
             It starts on when an object has levels, until you set it yourself. Godot makes \
             its own levels when it imports a file, so it doesn't need these",
        ));
    });
    texture_row(ui, choice);
    // The realism maps (decision 0208), while a material going out has
    // them.
    if choice.textures != fileio::export::TextureFormat::None
        && textures
            .iter()
            .any(|t| t.map != fileio::export::TextureMap::Colour)
    {
        packing_row(ui, choice);
        if textures
            .iter()
            .any(|t| t.map == fileio::export::TextureMap::Normal)
        {
            normal_row(ui, choice);
        }
    }
    if choice.textures != fileio::export::TextureFormat::None && !textures.is_empty() {
        pixel_art_row(ui, choice);
    }
    match choice.preset {
        Some(preset) => {
            dialog::row(ui, tr("File settings"), |ui| {
                dialog::locked(ui, &settings_line(preset)).on_hover_text(tr(
                    "Set by Made for. Choose Custom settings to change them.",
                ));
            });
            if preset == ExportPreset::SubstancePainter {
                dialog::row(ui, tr("Before baking"), |ui| {
                    if ui
                        .button(tr("Check for baking…"))
                        .on_hover_text(tr(
                            "List what would spoil the bake, in plain words, with one-click \
                             fixes",
                        ))
                        .clicked()
                    {
                        *bake = true;
                    }
                });
            }
        }
        None => custom_settings(ui, choice),
    }
    dialog::help(
        ui,
        tr(
            "Shading goes out as you see it: by angle on objects whose Smoothing (Attributes) \
         is By angle, otherwise by the edges you marked hard.",
        ),
    );
    dialog::divider(ui);
    let go_there = game_project_note(ui, game);
    dialog::divider(ui);
    dialog::heading(ui, tr("What goes out"));
    ui.add_space(2.0);
    let number = |of: fn(&ExportSummary) -> usize, one, many| match &summary {
        Ok(summary) => (thousands(of(summary)), plural(of(summary), one, many)),
        Err(_) => (COUNTING.to_string(), many),
    };
    dialog::tiles(
        ui,
        &[
            number(|s| s.objects, tr("object"), tr("objects")),
            number(|s| s.triangles, tr("triangle"), tr("triangles")),
            number(|s| s.materials, tr("material"), tr("materials")),
        ],
    );
    if let Err(how) = summary {
        counting(ui, how);
    }
    ui.add_space(4.0);
    dialog::help(ui, collision);
    texture_budget(ui, choice, textures);
    graph_check(ui, choice, graph_checks);
    go_there
}

/// What a number shows while it is being counted.
pub(super) const COUNTING: &str = "…";

/// The line under the numbers while they aren't known.
pub(super) fn counting(ui: &mut Ui, how: Counting) {
    if how == Counting::Failed {
        dialog::help(
            ui,
            tr("Something went wrong counting what goes out. You can still export."),
        );
        return;
    }
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(12.0));
        dialog::help(
            ui,
            tr("Counting what goes out… You can export without waiting for it."),
        );
    });
}

/// What to know about the materials made by graphs going out (decision
/// 0262): baked into the textures, with anything that won't come out as
/// the app shows it, and what to do about it.
fn graph_check(ui: &mut Ui, choice: &ExportChoice, checks: &[String]) {
    if checks.is_empty() || choice.textures == fileio::export::TextureFormat::None {
        return;
    }
    ui.add_space(6.0);
    dialog::heading(ui, tr("Material graphs"));
    for check in checks {
        ui.label(RichText::new(check).color(theme::WARNING).size(12.0));
    }
}

/// The Textures row (decision 0204): PNG, TGA or left out, and the
/// padding round the UV pieces.
fn texture_row(ui: &mut Ui, choice: &mut ExportChoice) {
    use fileio::export::TextureFormat;
    let name = |f: TextureFormat| match f {
        TextureFormat::Png => tr("PNG"),
        TextureFormat::Tga => tr("TGA"),
        TextureFormat::None => tr("Leave out"),
    };
    dialog::row(ui, tr("Textures"), |ui| {
        ui.add_space(ui.spacing().item_spacing.x);
        egui::ComboBox::from_id_salt("export_textures")
            .selected_text(name(choice.textures))
            .show_ui(ui, |ui| {
                for f in TextureFormat::ALL {
                    ui.selectable_value(&mut choice.textures, f, name(f));
                }
            })
            .response
            .on_hover_text(tr(
                "How your painted textures go out: inside a glTF file (always PNG, as glTF \
                 wants), or beside an OBJ file and named in its materials",
            ));
        if choice.textures != TextureFormat::None {
            // Its name is long: the two stay together on a line of their own.
            ui.end_row();
            let label = ui.label(tr("Space painted beyond pieces"));
            ui.add(
                NumberField::new(&mut choice.padding)
                    .range(0..=fileio::export::textures::MAX_PADDING)
                    .suffix(tr(" px")),
            )
            .labelled_by(label.id)
            .on_hover_text(tr(
                "How far each piece's colours are spread past its edges, so the game's \
                 smaller copies of the texture don't pull in the colour around it. 8 px suits \
                 most textures; more for ones seen from far away",
            ));
        }
    });
}

/// The live preview switch's name (decision 0212).
pub(crate) const LIVE_LABEL: &str = crate::text!("Update the game live");

/// The Realism maps row (decision 0208): what of the roughness, metal
/// and glow goes beside the file.
fn packing_row(ui: &mut Ui, choice: &mut ExportChoice) {
    use fileio::export::ChannelPacking;
    let name = |p: ChannelPacking| match p {
        ChannelPacking::Standard => tr("In the file"),
        ChannelPacking::Orm => tr("ORM beside it"),
        ChannelPacking::UnityMask => tr("Unity mask map beside it"),
        ChannelPacking::Separate => tr("Separate maps beside it"),
    };
    let hint = |p: ChannelPacking| match p {
        ChannelPacking::Standard => tr(
            "Only the file's own: a glTF holds roughness and metal in its own map (an ORM, \
             which Godot, Unreal and Blender read); an OBJ gets an ORM beside it",
        ),
        ChannelPacking::Orm => tr(
            "An ORM file beside the model too: occlusion, roughness and metal in red, green \
             and blue, as Godot's and Unreal's materials take them",
        ),
        ChannelPacking::UnityMask => tr(
            "Unity's mask map beside the model: metal, occlusion, detail mask and smoothness \
             in red, green, blue and alpha, for Unity's HDRP materials",
        ),
        ChannelPacking::Separate => tr(
            "Every map as its own file beside the model: colour, roughness and metal as grey, \
             height as grey and glow when painted, for tools that want \
             them apart",
        ),
    };
    dialog::row(ui, tr("Realism maps"), |ui| {
        ui.add_space(ui.spacing().item_spacing.x);
        egui::ComboBox::from_id_salt("export_packing")
            .selected_text(name(choice.packing))
            .show_ui(ui, |ui| {
                for p in ChannelPacking::ALL {
                    ui.selectable_value(&mut choice.packing, p, name(p))
                        .on_hover_text(hint(p));
                }
            })
            .response
            .on_hover_text(tr(
                "How the roughness, metal and glow you painted go out. Glow always goes as \
                 an emissive map",
            ));
    });
}

/// The Normal maps row (decision 0211): which way green points in
/// normal maps beside the file.
fn normal_row(ui: &mut Ui, choice: &mut ExportChoice) {
    dialog::row(ui, tr("Normal maps"), |ui| {
        ui.selectable_value(&mut choice.green_down, false, tr("Green up (OpenGL)"))
            .on_hover_text(tr("As Godot, Unity and Blender read them"));
        ui.selectable_value(&mut choice.green_down, true, tr("Green down (DirectX)"))
            .on_hover_text(tr(
                "As Unreal Engine reads them. A glTF's own normal map is always green up, \
                 as glTF says; this is for the files beside it",
            ));
    });
}

/// The Pixel art row (decision 0287): textures read crisp, with no
/// smoothing between texels.
fn pixel_art_row(ui: &mut Ui, choice: &mut ExportChoice) {
    dialog::row(ui, tr("Pixel art"), |ui| {
        dialog::chip(ui, &mut choice.crisp, tr("Crisp pixels")).on_hover_text(
            if choice.format == fileio::export::ExportFormat::Glb {
                tr(
                    "Tells the game to show the textures' pixels as sharp squares, with no \
                     smoothing between them, as pixel art needs. Godot and Unity read it from \
                     the glTF file. Paint at the texture size you want the pixels to be",
                )
            } else {
                tr(
                    "An OBJ file can't say how its textures are smoothed: set them to nearest \
                     (Point) filtering in the game engine instead, or export as glTF",
                )
            },
        );
    });
}

/// The texture budget (decision 0204): each painted texture going out,
/// its size, kind and what it takes on the graphics card.
fn texture_budget(ui: &mut Ui, choice: &ExportChoice, textures: &[fileio::export::TextureReport]) {
    if textures.is_empty() || choice.textures == fileio::export::TextureFormat::None {
        return;
    }
    let format = match (choice.format, choice.textures) {
        (fileio::export::ExportFormat::Glb, _) | (_, fileio::export::TextureFormat::Png) => {
            tr("PNG")
        }
        _ => tr("TGA"),
    };
    ui.add_space(6.0);
    dialog::heading(ui, tr("Texture budget"));
    let mut total = 0;
    for t in textures {
        total += t.gpu_bytes;
        // The same words as the Material mode's budget (decision 0260).
        let map = crate::material::budget::map_word(t.map);
        let format = if t.inside { tr("PNG") } else { format };
        dialog::help(
            ui,
            crate::trf!(
                "{} {}: {} × {} {}, {} on the graphics card",
                t.material,
                map,
                t.size,
                t.size,
                format,
                crate::format_bytes(t.gpu_bytes)
            ),
        );
    }
    dialog::help(
        ui,
        crate::trf!(
            "In all: {} on the graphics card, with the smaller copies games make",
            crate::format_bytes(total)
        ),
    );
}

/// A preset's file settings in one line: "glTF · metres · Y up ·
/// triangles".
pub(crate) fn settings_line(preset: ExportPreset) -> String {
    let settings = preset.settings();
    if settings.format == ExportFormat::Stl {
        // Its units are chosen beside it (decision 0298).
        return format!(
            "{} · {} · {} · {}",
            settings.format.name(),
            tr("binary"),
            tr("Z up"),
            tr("triangles")
        );
    }
    let options = settings.format.options(&ExportOptions {
        units: settings.units,
        up: settings.up,
        triangulate: settings.triangulate,
        ..ExportOptions::default()
    });
    format!(
        "{} · {} · {} · {}",
        settings.format.name(),
        match options.units {
            FileUnits::Metres => tr("metres"),
            FileUnits::Centimetres => tr("centimetres"),
        },
        match options.up {
            UpAxis::Y => tr("Y up"),
            UpAxis::Z => tr("Z up"),
        },
        if options.triangulate {
            tr("triangles")
        } else {
            tr("polygons kept")
        }
    )
}

/// The file's settings, to choose by hand (Custom settings).
pub(super) fn custom_settings(ui: &mut Ui, choice: &mut ExportChoice) {
    dialog::row(ui, tr("File type"), |ui| {
        dialog::segmented(
            ui,
            &mut choice.format,
            &[
                (
                    ExportFormat::Glb,
                    tr("glTF (.glb)"),
                    tr(
                        "For Godot, Unity, Unreal Engine and Substance Painter: each object at its \
                     pivot",
                    ),
                ),
                (
                    ExportFormat::Obj,
                    tr("OBJ (.obj)"),
                    tr("Plain, read by almost every 3D program"),
                ),
                (
                    ExportFormat::Stl,
                    tr("STL (.stl)"),
                    tr("For 3D printing: only the shapes, as triangles, for a slicer"),
                ),
            ],
        );
    });
    let fixed = choice.format.fixes_space();
    ui.show_when(
        !fixed,
        tr("This kind of file always has the same units and axes"),
        |ui| {
            dialog::row(ui, tr("Units"), |ui| {
                dialog::segmented(
                    ui,
                    &mut choice.units,
                    &[
                        (
                            FileUnits::Metres,
                            tr("Metres"),
                            tr("1 unit in the file is 1 m: Godot, Unity, Substance Painter"),
                        ),
                        (
                            FileUnits::Centimetres,
                            tr("Centimetres"),
                            tr("1 unit in the file is 1 cm: Unreal Engine"),
                        ),
                    ],
                );
            });
            dialog::row(ui, tr("Up axis"), |ui| {
                dialog::segmented(
                    ui,
                    &mut choice.up,
                    &[
                        (
                            UpAxis::Y,
                            tr("Y up"),
                            tr("Godot, Unity, Unreal's OBJ import and Substance Painter"),
                        ),
                        (
                            UpAxis::Z,
                            tr("Z up"),
                            tr("As in this app; Blender and 3ds Max's own axes"),
                        ),
                    ],
                );
            });
            dialog::row(ui, tr("Triangles"), |ui| {
                ui.checkbox(&mut choice.triangulate, tr("Cut polygons into triangles"))
                    .on_hover_text(tr(
                        "Cut every polygon into triangles the same way the viewport does, so a \
                     bake in Substance Painter matches the game exactly",
                    ));
            });
        },
    );
    let note = match choice.format {
        ExportFormat::Glb => {
            tr("glTF is always metres, Y up and triangles: every program reads it that way.")
        }
        ExportFormat::Stl => tr(
            "STL is always triangles with Z up, as slicers read it; its units are chosen \
             under Print units.",
        ),
        ExportFormat::Obj => return,
    };
    dialog::help(ui, note);
}

/// The General section's word on the game project folder: whether every
/// save exports into it, and where. Gives back whether "Game project" was
/// clicked.
fn game_project_note(ui: &mut Ui, game: GameProjectView<'_>) -> bool {
    let on = game.target.is_some_and(|t| t.on_save);
    dialog::heading_with_pill(ui, tr("Game project"), on);
    let engine_name = game.engine.map(|(engine, _)| engine.name());
    match (game.target, game.into) {
        (Some(target), Some(into)) => {
            if target.on_save {
                dialog::help(
                    ui,
                    crate::trf!(
                        "Every time you save the project, the model is also exported into \
                         your game project, so {} picks up the change by itself. It goes to:",
                        engine_name.unwrap_or(tr("the game engine"))
                    ),
                );
            } else {
                dialog::help(
                    ui,
                    tr(
                        "Exporting on every save is off. File → Export to game project exports \
                     into it when you choose. It goes to:",
                    ),
                );
            }
            let file = format!(
                "{}.{}",
                into.name,
                into.preset.settings().format.extension()
            );
            let place = match game.engine {
                Some((engine, project)) => {
                    let inside = into
                        .folder
                        .strip_prefix(project)
                        .ok()
                        .map(|rest| {
                            rest.components()
                                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let mut parts = vec![format!("{} ({})", file_name(project), engine.name())];
                    parts.extend(inside);
                    parts.push(file);
                    parts.join(" › ")
                }
                None => into.folder.join(file).display().to_string(),
            };
            dialog::place(ui, &place).on_hover_text(into.folder.display().to_string());
        }
        _ => {
            dialog::help(
                ui,
                tr(
                    "Pick a folder inside your Godot, Unity or Unreal Engine project, and every \
                 save exports the model into it too, so the engine picks up the change by \
                 itself.",
                ),
            );
        }
    }
    let mut clicked = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let words = if game.target.is_some() {
            tr("Change the folder or switch it off under ")
        } else {
            tr("Set it up under ")
        };
        ui.label(
            RichText::new(words)
                .font(dialog::help_font())
                .color(theme::TEXT_WEAK),
        );
        clicked = ui
            .link(RichText::new(tr("Game project")).font(dialog::help_font()))
            .clicked();
        ui.label(
            RichText::new(tr(" in the list."))
                .font(dialog::help_font())
                .color(theme::TEXT_WEAK),
        );
    });
    clicked
}

/// The Export window's Game project section: the folder and its engine,
/// Export on every save, and choosing or clearing it. A change is put in
/// `change`; `choose` asks for a folder.
fn game_project(
    ui: &mut Ui,
    target: Option<&scene::ExportTarget>,
    engine: Option<&(Engine, PathBuf)>,
    fallback: ExportPreset,
    change: &mut Option<Option<scene::ExportTarget>>,
    choose: &mut bool,
) {
    dialog::heading_with_pill(ui, tr("Game project"), target.is_some_and(|t| t.on_save));
    dialog::help(
        ui,
        tr(
            "Export straight into a Godot, Unity or Unreal Engine project: pick the folder inside \
         it that your models go in. Every save then exports the model there too, named after \
         the project, so the engine picks up the change by itself.",
        ),
    );
    ui.add_space(4.0);
    match target {
        None => {
            dialog::row(ui, tr("Folder"), |ui| {
                ui.label(RichText::new(tr("None chosen")).color(theme::TEXT_WEAK));
            });
        }
        Some(target) => {
            dialog::row(ui, tr("Folder"), |ui| {
                dialog::place(ui, &target.folder);
            });
            dialog::row(ui, tr("Engine"), |ui| {
                ui.label(match engine {
                    Some((engine, project)) => crate::trf!(
                        "In the {} project {}: exported as {} with its settings.",
                        engine.name(),
                        file_name(project),
                        engine.preset().settings().format.name()
                    ),
                    None => crate::trf!(
                        "Not inside a Godot, Unity or Unreal Engine project: exported with \
                         {}'s settings (Made for picks which).",
                        fallback.name()
                    ),
                });
            });
            dialog::row(ui, tr("On save"), |ui| {
                let mut on_save = target.on_save;
                if ui
                    .checkbox(&mut on_save, tr("Export on every save"))
                    .on_hover_text(tr(
                        "Each time you save the project, export it into this folder too, named \
                         after the project, so the engine picks up the change",
                    ))
                    .changed()
                {
                    *change = Some(Some(scene::ExportTarget {
                        on_save,
                        ..target.clone()
                    }));
                }
            });
            // The live engine preview (decision 0212).
            dialog::row(ui, tr("While painting"), |ui| {
                let mut live = target.live;
                if ui
                    .checkbox(&mut live, tr(LIVE_LABEL))
                    .on_hover_text(tr(
                        "A moment after each change to the painting, export into this folder, \
                         so the engine shows it as you paint (Godot picks up changed files by \
                         itself). Saving isn't needed",
                    ))
                    .changed()
                {
                    *change = Some(Some(scene::ExportTarget {
                        live,
                        ..target.clone()
                    }));
                }
            });
        }
    }
    ui.add_space(4.0);
    dialog::row(ui, "", |ui| {
        if ui
            .button(tr("Choose folder…"))
            .on_hover_text(tr(
                "Pick the folder inside your game project the models go in",
            ))
            .clicked()
        {
            *choose = true;
        }
        if target.is_some()
            && ui
                .button(tr("Clear"))
                .on_hover_text(tr("Stop exporting into a game project"))
                .clicked()
        {
            *change = Some(None);
        }
    });
}
