//! The Attributes panel: the settings of the selected object. Its name
//! and whether it is shown, and for a primitive its shape settings (size,
//! segments and so on), which change the shape as you drag or type.
//!
//! Like the Objects panel, the panel never changes the scene itself: it
//! hands back commands. Dragging a value changes it every frame, so those
//! commands are merged into one undo step per drag (or per value typed).

pub(crate) mod amounts;
mod array_rows;
mod axis_deform_rows;
pub(crate) mod brush_rows;
pub(crate) mod channel_view;
mod collision_rows;
pub(crate) mod colour_picker;
mod crease_rows;
mod curve_points;
mod curve_rows;
mod decimate_rows;
mod displace_rows;
mod edits;
mod fields;
pub(crate) mod folds;
pub(crate) mod form_rows;
mod last_edit;
mod lattice_rows;
mod level_rows;
pub(crate) mod levels_panel;
pub(crate) mod live_bevel_rows;
mod lods_pointer;
mod materials;
mod mesh_check;
pub(crate) mod modifier_rows;
mod object_rows;
pub(crate) use object_rows::kind_words;
pub(crate) mod outline_rows;
mod paint_panel;
mod picture_rows;
mod quadify_rows;
mod scatter_rows;
mod script_rows;
mod seam_section;
pub(crate) mod shape_rows;
mod shell_rows;
pub(crate) mod stepper;
mod struts_rows;
mod tool_rows;
mod tool_section;
mod triangulate_rows;
mod weighted_rows;
mod weld_rows;
mod wrap_rows;

use crate::focus::WhyNot;
use crate::objects::DocRequest;
use crate::panels::placeholder;
use crate::text::tr;
use crate::theme;
use crate::transforming::Tool;
use crate::units::Units;
pub(crate) use brush_rows::{
    BrushSettings, BrushTarget, MirrorAxis, PaintOn, PaintTool, PictureFor, SizeSpace, StayOn,
    kind_name,
};
pub(crate) use crease_rows::{SelectedEdgeValue, SelectedEdges};
pub(crate) use curve_points::CurveLook;
use edits::edits_section;
pub(crate) use edits::{DELETE_EDIT_LABEL, FREEZE_LABEL, OpenedEdit, edit_warning};
use egui::{RichText, Ui, vec2};
pub(crate) use last_edit::{last_edit, made_by};
#[cfg(test)]
pub(crate) use level_rows::{EDIT_LEVEL, MAKE_BY_HAND};
#[cfg(test)]
pub(crate) use lods_pointer::OPEN_LEVELS;
use mesh_check::{MeshChecker, mesh_section};
use object_rows::{collision_row, heading, primitive_of, smoothing_row};
use scene::{Command, Document, EditId, Grouping, ObjectId, ObjectKind, Primitive};
pub(crate) use shape_rows::{ShapeAsk, ShapeKind, ShapeLays, ShapeSettings};
pub(crate) use tool_section::{BevelLook, GrooveLook, HardAngle, JoinLook, LoopLook};
// The tests reach these through `crate::attributes::`, as when they were
// defined here.
#[cfg(test)]
pub(crate) use edits::CLOSE_EDIT_LABEL;
#[cfg(test)]
pub(crate) use last_edit::CHANGE_LAST_EDIT_LABEL;

/// Width of the column of setting names, so both sections line up.
const LABEL_WIDTH: f32 = 110.0;
/// The narrowest that column gets when the panel is narrow.
const LABEL_WIDTH_MIN: f32 = 70.0;
/// The gap between the names and their values.
const LABEL_GAP: f32 = 12.0;
/// Width of a text field (the name), matching a value field with its
/// arrows.
const FIELD_WIDTH: f32 = stepper::NUMBER_WIDTH + 16.0;

/// The names' column in a panel as wide as `ui`: [`LABEL_WIDTH`], or less
/// when the values beside it would be cut off at the panel's edge.
fn label_width(ui: &Ui) -> f32 {
    (ui.available_width() - LABEL_GAP - FIELD_WIDTH).clamp(LABEL_WIDTH_MIN, LABEL_WIDTH)
}

/// The narrowest panel that shows names and controls in two columns.
const TWO_COLUMNS: f32 = 235.0;

/// A table of settings, kept by its id: the names in one column and the
/// controls in the other, or, in a panel too narrow for both (decision
/// 0370), each control after its name, on the next line where it has no room.
struct SettingsTable<I>(I);

impl<I: egui::AsIdSalt> SettingsTable<I> {
    fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let room = ui.available_width();
        // How wide it was in columns, if that was more than it had.
        let wide = ui.make_persistent_id(&self.0).with("wide");
        let wanted: f32 = ui.data(|d| d.get_temp(wide)).unwrap_or(0.0);
        if room < TWO_COLUMNS.max(wanted) {
            return ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                add(ui)
            });
        }
        let shown = egui::Grid::new(self.0)
            .num_columns(2)
            .min_col_width(label_width(ui))
            .spacing(vec2(12.0, 6.0))
            .show(ui, add);
        let wanted = shown.response.rect.width();
        if wanted > room + 1.0 {
            ui.data_mut(|d| d.insert_temp(wide, wanted));
            ui.ctx()
                .request_discard("settings lie over the panel's edge");
        }
        shown
    }
}

/// How wide a drop-down is: a text field's width, or what the line has.
fn field_width(ui: &mut Ui) -> f32 {
    if !ui.layout().main_wrap() {
        return FIELD_WIDTH;
    }
    crate::fitting::next_line_under(ui, FIELD_WIDTH);
    FIELD_WIDTH.min(ui.available_size_before_wrap().x)
}

/// The Attributes panel's own state.
#[derive(Debug, Clone, Default)]
pub(crate) struct AttributesPanel {
    /// Counts drags, typed values and clicks, so each one is its own undo
    /// step (and every frame of one drag is the same step).
    gesture: u64,
    /// Whether the outline's colour picker was changing last frame: one
    /// drag across it is one undo step.
    dragging_colour: bool,
    /// A name being typed, for which object.
    name_draft: Option<(ObjectId, String)>,
    /// The change asked for last while it is still being worked out (set by
    /// the workbench): its settings are shown rather than the shape's, so a
    /// drag goes on from the value it has reached.
    pub(crate) asked: Option<Command>,
    /// The mesh check, run only when the shape changes.
    checker: MeshChecker,
    /// The tool in use (set by the workbench each frame): Extrude and
    /// Inset show their settings at the top.
    pub(crate) tool: Tool,
    /// The tools' amounts by number, and what was asked of them (decision
    /// 0374).
    pub(crate) by_number: amounts::ByNumber,
    /// Whether Extrude and Inset keep neighbours together (the Keep
    /// together switch), for the next drag (decision 0038).
    pub(crate) grouping: Grouping,
    /// Bevel's rows and profile, for the next drag (decision 0040).
    pub(crate) bevel: BevelLook,
    /// Groove's width and sides, for the next drag (decision 0086).
    pub(crate) groove: GrooveLook,
    /// Loop cut's number of cuts, for the next cut (decision 0047).
    pub(crate) loop_cut: LoopLook,
    /// Whether Slit cuts through to the far side (decision 0049).
    pub(crate) slit_through: bool,
    /// Extrude's bend, for the next drag (decision 0050).
    pub(crate) bend: scene::Bend,
    /// Extrude's way, end size, steps and flat end, for the next drag
    /// (decision 0070).
    pub(crate) extrude: scene::ExtrudeShape,
    /// Whether Extrude's next drag grows strips from open edges rather
    /// than pushing polygons out (set by the workbench each frame): in the
    /// Edges or Points mode, unless the selection goes all the way round a
    /// polygon (decision 0127). A strip grows flat, so the shape and bend
    /// rows are greyed out then.
    pub(crate) extrude_grows_strips: bool,
    /// Connect's cuts and Bridge's rows and twist (decision 0051).
    pub(crate) join: JoinLook,
    /// Hard edges by angle's angle, for its next use (decision 0053).
    pub(crate) hard_angle: HardAngle,
    /// Quadify now's settings, for its next use (decision 0150).
    pub(crate) quadify: scene::QuadifyOptions,
    /// Weld by distance now's settings, for its next use (decision 0152).
    pub(crate) weld: scene::WeldOptions,
    /// The curve commands' radius and count, and what the Curve points
    /// section asked for (decision 0139).
    pub(crate) curve: CurveLook,
    /// The Materials section's names being typed and its message.
    materials: materials::MaterialsState,
    /// How many polygons of the shown object are selected, in the
    /// Polygons mode (set by the workbench each frame); `None` in other
    /// modes. Assign needs some.
    pub(crate) polygons_selected: Option<usize>,
    /// The material slot whose Assign button was clicked, for the
    /// workbench to give the selected polygons (decision 0074).
    pub(crate) assign: Option<u32>,
    /// The material whose Image… button was clicked, for the workbench
    /// to import an image as a paint layer on its texture set (decision
    /// 0177).
    pub(crate) import_image: Option<String>,
    /// A graph to give a material (or `None` to take its graph back),
    /// asked in the Materials section, with the shape it is on (decision
    /// 0262).
    pub(crate) give_graph: Option<(scene::ObjectId, String, Option<matgraph::GraphId>)>,
    /// Whether Paint mode is on: the brush's settings come first
    /// (decision 0179).
    pub(crate) painting: bool,
    /// Whether the layout has the Paint tab (decision 0213): then the
    /// brush's settings are there, not here. Set by the workbench each
    /// frame.
    pub(crate) brush_in_paint_tab: bool,
    /// Whether the floating brush bar is over a view (decision 0213):
    /// then its size, flow, hardness, spacing, mirror and colour are
    /// there, not in the panel. Set by the workbench each frame.
    pub(crate) brush_bar_shown: bool,
    /// Asked by a double-click in the shelf's Colours tab: the brush
    /// bar opens its colour picker (decision 0213).
    pub(crate) open_colour_picker: bool,
    /// What the views show of the painting (decision 0213), set by the
    /// workbench each frame from the paint preview.
    pub(crate) channel_shown: channel_view::ChannelView,
    /// A channel button clicked, for the workbench to show.
    pub(crate) channel_asked: Option<channel_view::ChannelView>,
    /// The paint brush's settings.
    pub(crate) brush: BrushSettings,
    /// What the brush paints on, for the panel to show.
    pub(crate) brush_target: BrushTarget,
    /// The Seam blend layer Blend seams (9) marks seams on, set by the
    /// workbench each frame (decision 0293): its material and the layer's
    /// state.
    pub(crate) seam_tool: (String, crate::paint_layers::seam_rows::SeamView),
    /// Whether a shape waits to be laid, set by the workbench, and what its
    /// buttons asked.
    pub(crate) shape_waits: bool,
    pub(crate) shape_asked: Option<ShapeAsk>,
    /// What the Blend seams section asked for, for the workbench.
    pub(crate) seam_asked: Option<crate::paint_layers::seam_rows::SeamAsk>,
    /// Whether the Blend seams section's width is being dragged or typed.
    pub(crate) seam_dragging: bool,
    /// Whether the project has trim rows, so the brush offers to stay in
    /// one (decision 0202).
    pub(crate) trim_rows: bool,
    /// Whether the texture set painted uses the realism channels, so the
    /// brush offers them (decision 0207).
    pub(crate) realism: bool,
    /// Whether "From the texture" was clicked (decision 0205): the
    /// workbench turns the selected objects' painting into vertex colours.
    pub(crate) vertex_from_texture: bool,
    /// The colour picker under the brush (decision 0183).
    pub(crate) colour: colour_picker::ColourPicker,
    /// Whether Pick (P) is waiting for a click in a view.
    pub(crate) picking: bool,
    /// The pen's state, shown under the brush (decision 0184).
    pub(crate) pen: Option<crate::PenState>,
    /// Where the picture over the views lies, and whether brushes paint
    /// through it (decisions 0186 and 0353).
    pub(crate) projection: brush_rows::ProjectionSettings,
    /// The picture projection paints, by its file's name, once chosen.
    pub(crate) stencil_name: Option<String>,
    /// The picture the brush's tip is, ready to paint with, kept by the
    /// workbench (decision 0349).
    pub(crate) tip_picture: Option<std::sync::Arc<paint::TipPicture>>,
    /// The pictures of brushes shown on the shelf, in the brush list and in
    /// the Paint tab.
    pub(crate) brush_pictures: crate::brush_pictures::BrushPictures,
    /// Picture… was clicked: the workbench asks which.
    pub(crate) choose_stencil: bool,
    /// The picture over the views is to be laid on the model as a decal.
    pub(crate) decal_asked: bool,
    /// What that picture is for.
    pub(crate) picture_for: PictureFor,
    /// Whether a clone source is set.
    pub(crate) clone_source_set: bool,
    /// What the colour picker asked of the project's palettes, for the
    /// workbench.
    pub(crate) palette_requests: Vec<colour_picker::PaletteRequest>,
    /// The selected edges' creases and bevel weights, in the Edges mode
    /// (set by the workbench each frame); `None` in other modes
    /// (decisions 0143 and 0149).
    pub(crate) selected_edges: Option<SelectedEdges>,
    /// A crease or bevel weight set in its field, with the gesture it was
    /// set by, for the workbench to record on the selected edges.
    pub(crate) edge_value_asked: Option<(crate::edge_values::EdgeValue, f32, u64)>,
    /// The edit opened from the edit list (decision 0092), shown in place
    /// of the Last edit while its object is the one selected.
    pub(crate) opened: Option<OpenedEdit>,
    /// The modifier clicked in the Objects panel (decision
    /// 0168): while its object is the one selected, the panel shows only
    /// that modifier's settings.
    pub(crate) picked_modifier: crate::modifier_list::Picked,
    /// For each object shown, its last edit and the selection it was made
    /// with (decision 0120): the id its next edit would get, and the
    /// document's element revision then. Once something else is selected,
    /// the Last edit is left alone and the panel shows the tool's settings
    /// for the next use.
    last_anchors: std::collections::HashMap<ObjectId, (EditId, u64)>,
    /// Asked for by the Levels of detail line's button: the workbench
    /// brings the Levels panel to the front (decision 0165).
    pub(crate) show_levels: bool,
    /// The sculpting brushes' settings and the sculpt's look (decision
    /// 0304), shown in the Sculpt tab, the brush bar and the shelf.
    pub(crate) sculpt: crate::sculpt_tab::SculptSettings,
    /// The script command whose run is the last thing done, with its
    /// settings (decision 0305): set by the workbench each frame.
    pub(crate) script: Option<crate::workbench::ScriptView>,
    /// Its settings as changed here, for the workbench to run it again
    /// with.
    pub(crate) script_asked: Option<Vec<(String, script::SettingValue)>>,
}

impl AttributesPanel {
    /// Whether the next extrude bends (then its way, end size, steps and
    /// flat end don't apply).
    pub(crate) fn extrude_bends(&self) -> bool {
        self.bend.bends()
    }
}

/// The menu entries for the units lengths are shown in.
pub(crate) fn unit_entries(ui: &mut Ui, units: &mut Units) {
    for choice in Units::ALL {
        if ui
            .radio(*units == choice, choice.name())
            .on_hover_text(crate::trf!(
                "Show and type lengths in {}",
                choice.name().to_lowercase()
            ))
            .clicked()
        {
            *units = choice;
            ui.close();
        }
    }
}

/// Copy settings and Paste settings, for the Attributes panel's Edit menu
/// and the Objects panel's right-click menu. The copied settings live in
/// `clipboard`.
pub(crate) fn settings_entries(
    ui: &mut Ui,
    doc: &Document,
    clipboard: &mut Option<Primitive>,
    out: &mut Vec<DocRequest>,
) {
    let selection = doc.selection();
    let single = match selection.as_slice() {
        [one] => primitive_of(doc, *one),
        _ => None,
    };
    if ui
        .add_enabled(single.is_some(), egui::Button::new(tr("Copy settings")))
        .on_hover_text(tr("Copy the selected shape's settings"))
        .greyed_because(tr("Select one shape to copy its settings"))
        .clicked()
    {
        *clipboard = single;
        ui.close();
    }
    let targets: Vec<ObjectId> = match clipboard {
        Some(copied) => selection
            .iter()
            .copied()
            .filter(|id| primitive_of(doc, *id).is_some_and(|p| p.kind() == copied.kind()))
            .collect(),
        None => Vec::new(),
    };
    let paste = match clipboard {
        Some(copied) => crate::trf!("Paste {} settings", copied.name().to_lowercase()),
        None => tr("Paste settings").to_string(),
    };
    if ui
        .add_enabled(!targets.is_empty(), egui::Button::new(paste))
        .on_hover_text(tr(
            "Give the selected shapes of the same kind the copied settings",
        ))
        .greyed_because(tr(
            "Copy a shape's settings, then select shapes of the same kind",
        ))
        .clicked()
        && let Some(primitive) = *clipboard
    {
        out.push(DocRequest::Run(Command::SetPrimitive {
            ids: targets,
            primitive,
        }));
        ui.close();
    }
}

impl AttributesPanel {
    /// The panel's menu line: Edit and Units.
    pub(crate) fn menus(
        &mut self,
        ui: &mut Ui,
        doc: &Document,
        shared: &mut Shared<'_>,
        out: &mut Vec<DocRequest>,
    ) {
        crate::dialog::menu(ui, tr("Edit"), |ui| {
            settings_entries(ui, doc, shared.clipboard, out)
        });
        crate::dialog::menu(ui, tr("Units"), |ui| unit_entries(ui, shared.units));
    }

    /// Draws the settings of the selection.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        doc: &Document,
        units: Units,
        out: &mut Vec<DocRequest>,
    ) {
        let selection = doc.selection();
        // A script command just run: its settings first, as the Last edit
        // of a tool shows (decision 0305).
        self.script_section(ui, units);
        // Extrude's and Inset's switch, unless the last edit shows its own
        // (which sets the tool's too, so there is only one to think about).
        let opened = match selection.as_slice() {
            [one] => self.opened_edit(doc, *one),
            _ => None,
        };
        let last_shown = match selection.as_slice() {
            _ if opened.is_some() => true,
            [one] if self.last_edit_is_live(doc, *one) => doc
                .scene()
                .object(*one)
                .and_then(|o| last_edit(&o.stack).map(|(_, _, op)| made_by(op, self.tool)))
                .unwrap_or(false),
            _ => false,
        };
        // Another tool's last edit (an extrude while Inset is in use) is
        // left out, so the panel only shows the settings of the tool in
        // use: its rows would otherwise read as the tool's own.
        let own_tool_shown = self.tool.has_settings() && !last_shown;
        if own_tool_shown {
            self.tool_section(ui, units);
        }
        if self.painting && !self.brush_in_paint_tab {
            self.trim_rows = !doc.scene().trim().rows.is_empty();
            self.brush_section(ui, doc.scene().paint().palettes());
        }
        // A modifier clicked in a list: only its settings (decision 0168),
        // under the settings of a tool in use.
        if let Some((id, index)) = crate::modifier_list::picked_place(doc, self.picked_modifier) {
            self.picked_modifier_view(ui, doc, id, index, units, out);
            return;
        }
        let id = match selection.as_slice() {
            [] => {
                return placeholder(
                    ui,
                    tr("Nothing selected"),
                    tr("Select an object or pick a tool, and its settings show up here."),
                );
            }
            [one] => *one,
            many => {
                return placeholder(
                    ui,
                    &crate::trf!("{} {object|objects} selected", many.len()),
                    tr("Select one object to see its settings."),
                );
            }
        };
        let Some(object) = doc.scene().object(id).cloned() else {
            return;
        };
        // Sideways too, so a row wider than a narrow panel can't push the
        // scroll bar past its edge.
        let scroll = crate::fitting::side_scroll("attributes");
        crate::fitting::rest_of_panel(ui, scroll, |ui| {
            heading(ui, &object.kind, &object.name);
            // The last extrude or inset first: it is what was just done.
            if !own_tool_shown {
                let stretch = scene::stretch_of(doc.scene().shape_matrix(id));
                match opened {
                    Some(edit) => self.opened_edit_section(
                        ui,
                        doc,
                        id,
                        edit,
                        &object.stack,
                        units,
                        stretch,
                        out,
                    ),
                    None if self.last_edit_is_live(doc, id) => {
                        let asked = out.len();
                        self.last_edit_section(ui, id, &object, units, stretch, out);
                        if last_shown {
                            for request in &out[asked..] {
                                if let DocRequest::RunMerging(command, _) = request {
                                    self.keep_changed_amount(doc, id, command);
                                }
                            }
                            self.again_button(ui);
                        }
                    }
                    None => self.left_edit_line(ui, doc, id, &object),
                }
            } else if opened.is_none() && !self.last_edit_is_live(doc, id) {
                // The tool's settings are at the top, for its next
                // use; the edit before them can still be opened.
                self.left_edit_line(ui, doc, id, &object);
            }
            // A curve that is only a line has no surface (decision
            // 0138): no collision, smoothing, booleans or materials.
            let solid = object.kind.has_shape()
                && !matches!(&object.kind, ObjectKind::Curve(c) if c.solid == scene::CurveSolid::Line);
            section(ui, tr("Basic"));
            SettingsTable("attributes_basic").show(ui, |ui| {
                self.name_row(ui, id, &object.name, out);
                label(ui, tr("Visible"), tr("Whether it is shown in the viewport"));
                let mut visible = object.visible;
                let switch = ui.checkbox(&mut visible, "");
                switch.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        true,
                        visible,
                        tr("Visible"),
                    )
                });
                if switch.changed() {
                    out.push(DocRequest::Run(Command::SetVisible {
                        ids: vec![id],
                        visible,
                    }));
                }
                ui.end_row();
                if solid {
                    collision_row(ui, id, object.collision, out);
                    self.collision_parts_rows(ui, id, &object, out);
                }
                if solid && !matches!(object.kind, ObjectKind::Instance(_)) {
                    smoothing_row(ui, id, object.hardness, out);
                }
                if solid {
                    self.outline_rows(ui, id, &object, units, out);
                }
            });
            if solid {
                collision_rows::collision_note(ui, doc.scene(), id);
            }
            if solid && !matches!(object.kind, ObjectKind::Instance(_)) {
                self.crease_section(ui);
            }
            if let ObjectKind::Instance(source) = &object.kind {
                section(ui, tr("Instance"));
                let original = doc
                    .scene()
                    .object(*source)
                    .map_or_else(|| "(gone)".to_string(), |o| o.name.clone());
                ui.label(crate::trf!("Shows the shape of: {}", original));
                ui.label(
                    RichText::new(tr(
                        "Change the original and every instance follows. Bake into shape \
                             (Ctrl + E) gives this one its own shape.",
                    ))
                    .small()
                    .color(theme::TEXT_WEAK),
                );
            }
            if let ObjectKind::Primitive(primitive) = &object.kind {
                section(ui, tr("Shape"));
                self.shape_rows(ui, id, *primitive, units, out);
            }
            if matches!(object.kind, ObjectKind::Curve(_)) {
                self.curve_section(ui, doc, id, units, out);
            }
            if matches!(object.kind, ObjectKind::Lattice(_)) {
                self.lattice_section(ui, doc, id, out);
            }
            if solid {
                crate::booleans::attributes_section(ui, doc, id, out);
                self.modifiers_section(ui, doc, id);
                self.lods_section(ui, doc, id);
                self.materials_section(ui, doc, id, out);
            }
            if let Some(shape) = doc.scene().evaluated(id) {
                let (report, current) = self.checker.report(id, &shape.mesh, ui.ctx());
                mesh_section(
                    ui,
                    report.as_ref(),
                    current,
                    matches!(object.kind, ObjectKind::Mesh(_)),
                );
            }
            if !object.stack.is_empty() {
                edits_section(ui, doc, id, &object.stack);
            }
        });
    }
}

/// What the Attributes panel shares with the rest of the window: the
/// copied settings and the units lengths are shown in.
pub(crate) struct Shared<'a> {
    /// Settings copied with Copy settings.
    pub(crate) clipboard: &'a mut Option<Primitive>,
    /// Metres or centimetres.
    pub(crate) units: &'a mut Units,
}

/// A section title with a thin line under it.
pub(crate) fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    let heading = ui.label(RichText::new(title).strong());
    crate::focus::heading(&heading, 2);
    ui.separator();
}

/// A row's label, explained on hover.
fn label(ui: &mut Ui, text: &str, help: &str) {
    ui.label(RichText::new(text).color(theme::TEXT_WEAK))
        .on_hover_text(help);
}

/// A note wrapped to the panel's width, in `color`, taking the height of
/// the taller of `shown` and `other` (what it says in another state), so
/// it doesn't jump when it changes between them.
fn steady_note(ui: &mut Ui, shown: &str, other: &str, color: egui::Color32) {
    let width = ui.available_width();
    let height = |text: &str| {
        egui::WidgetText::from(text)
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Wrap),
                width,
                egui::TextStyle::Body,
            )
            .size()
            .y
    };
    let tallest = height(shown).max(height(other));
    ui.allocate_ui_with_layout(
        vec2(width, tallest),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_min_height(tallest);
            ui.add(egui::Label::new(RichText::new(shown).color(color)).wrap());
        },
    );
}
