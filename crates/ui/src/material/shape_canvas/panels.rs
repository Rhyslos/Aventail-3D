//! The shape canvas's panel: the bar over it (back to the graph, the
//! tools, Add / Cut, the mirror line), the drawing area, the strip under
//! it showing what the box gives, and the basic shapes list and notes
//! over it. The pieces list beside it is in `list`.

use super::paint::{colour_image, grey_image};
use super::{BACK_LABEL, SHAPE_CANVAS_LABEL, ShapeTool};
use crate::dialog::help;
use crate::material::MaterialEditor;
use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme;
use egui::{Rect, RichText, Sense, Ui};
use glam::Vec2;
use matgraph::boxes::drawn_shape::{Look, drawn_on};
use matgraph::{SettingValue, Size};
use scene::Document;
use shapes::{Basic, Drawing, PieceKind, SheetOptions};
use std::sync::Arc;

/// The bar's height, the pieces list's width and the strip's height.
const BAR: f32 = 34.0;
const LIST: f32 = 270.0;
const STRIP: f32 = 132.0;
/// The least width and height the drawing keeps beside and over those.
const LEAST_AREA: f32 = 200.0;
/// The strip's pictures are this many pixels across.
const STRIP_SIDE: u32 = 128;
/// How big a new basic shape is, from its middle (a share of the texture).
const BASIC_RADIUS: f32 = 0.2;

/// The tools on the bar, in order.
const TOOLS: [ShapeTool; 6] = [
    ShapeTool::Select,
    ShapeTool::Move,
    ShapeTool::Rotate,
    ShapeTool::Scale,
    ShapeTool::All,
    ShapeTool::Pen,
];

impl MaterialEditor {
    /// The Material graph panel while the shape canvas is open.
    pub(crate) fn shape_tab(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        note: &mut Option<String>,
    ) {
        let full = ui.max_rect();
        ui.advance_cursor_after_rect(full);
        let Some(drawing) = self.shape_drawing(document) else {
            // The box is gone (undone, removed): back to the graph.
            self.shape = None;
            return;
        };
        let word_bar = crate::overflow::WordBar::across(ui, "shape", full, BAR);
        let bar = word_bar.rect;
        // In a small panel the drawing comes first: the pieces come with a
        // button on the bar, and what the box gives is left to its picture on
        // the graph (decision 0370).
        let small = full.width() < LIST + LEAST_AREA;
        let list_width = match small {
            false => LIST,
            true if self.shape.as_ref().is_some_and(|s| s.pieces_shown) => {
                LIST.min(full.width() - 60.0)
            }
            true => 0.0,
        };
        let strip_height = match full.height() - bar.height() < STRIP + LEAST_AREA {
            true => 0.0,
            false => STRIP,
        };
        let list = Rect::from_min_max(
            egui::pos2(full.right() - list_width, bar.bottom()),
            full.max,
        );
        let strip = Rect::from_min_max(
            egui::pos2(full.left(), full.bottom() - strip_height),
            egui::pos2(list.left(), full.bottom()),
        );
        let area = Rect::from_min_max(
            egui::pos2(full.left(), bar.bottom()),
            egui::pos2(list.left(), strip.top()),
        );
        if let Some(s) = self.shape.as_mut() {
            s.rect = Some(full);
            s.area = Some(area);
            // Pieces gone (undone) can't stay chosen.
            s.selected.retain(|id| drawing.piece(*id).is_some());
            if s.editing.is_some_and(|id| drawing.piece(id).is_none()) {
                s.editing = None;
                s.point = None;
            }
        }
        let response = ui.interact(area, ui.id().with("shape_canvas"), Sense::click_and_drag());
        crate::focus::tell_canvas(&response, tr(SHAPE_CANVAS_LABEL), || {
            self.drawing_in_words(&drawing)
        });
        self.navigate_shapes(ui, area, &response);
        self.use_shape_keys(ui.ctx(), document, note);
        let drawing = self.shape_drawing(document).unwrap_or(drawing);
        if let Some(s) = self.shape.as_mut() {
            s.outlines(&drawing);
        }
        self.shape_pointer(ui, area, &drawing, document, note);
        let drawing = self.shape_drawing(document).unwrap_or(drawing);
        if let Some(s) = self.shape.as_mut() {
            s.outlines(&drawing);
        }
        let painter = ui.painter_at(area);
        let pointer = ui.ctx().pointer_hover_pos();
        self.paint_shape_canvas(ui.ctx(), &painter, area, &drawing, pointer);
        if let Some(s) = self.shape.as_mut() {
            s.overlays.clear();
        }
        self.shape_note_overlay(ui, area, document, note);
        self.basic_list(ui, area, document, note);
        word_bar.show(ui, |ui| {
            self.shape_bar(ui, small, &drawing, document, note);
            true
        });
        if list_width > 0.0 {
            self.pieces_list(ui, list, &drawing, document, note);
        }
        if strip_height > 0.0 {
            self.what_it_gives(ui, strip, &drawing, document);
        }
    }

    /// Middle drag pans; the wheel zooms round the pointer.
    fn navigate_shapes(&mut self, ui: &Ui, area: Rect, response: &egui::Response) {
        let Some(s) = self.shape.as_mut() else { return };
        if response.dragged_by(egui::PointerButton::Middle) {
            let d = response.drag_delta();
            s.view.pan -= Vec2::new(d.x, d.y) / s.view.scale(area);
        }
        if response.hovered() && !egui::Popup::is_any_open(ui.ctx()) {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y + i.smooth_scroll_delta.x);
            if scroll != 0.0
                && let Some(at) = response.hover_pos()
            {
                s.view.wheel(area, at, scroll);
            }
        }
    }

    /// The bar over the canvas; in a `small` panel with a button for the
    /// pieces.
    fn shape_bar(
        &mut self,
        ui: &mut Ui,
        small: bool,
        drawing: &Arc<Drawing>,
        document: &mut Document,
        note: &mut Option<String>,
    ) {
        if ui.button(tr(BACK_LABEL)).clicked() {
            self.shape = None;
            *note = Some(tr("Back to the graph.").into());
            return;
        }
        ui.separator();
        let Some(tool) = self.shape.as_ref().map(|s| s.tool) else {
            return;
        };
        for t in TOOLS {
            if ui.selectable_label(tool == t, tr(t.label())).clicked() {
                self.choose_tool(t);
            }
        }
        if ui
            .button(tr("Basic shapes (B)"))
            .on_hover_text(tr("A circle, square, polygon or star"))
            .clicked()
            && let Some(s) = self.shape.as_mut()
        {
            s.list = s.area.map(|a| a.center());
        }
        ui.separator();
        let cut = self.shape.as_ref().is_some_and(|s| s.cut);
        let add_hint = tr("New shapes add to the shape");
        let cut_hint = tr("New shapes cut out of those under them (or hold Alt while drawing)");
        let add = ui.selectable_label(!cut, tr("Add"));
        if crate::focus::call(add, tr("Add: new shapes add"))
            .on_hover_text(add_hint)
            .clicked()
            && let Some(s) = self.shape.as_mut()
        {
            s.cut = false;
        }
        let cuts = ui.selectable_label(cut, tr("Cut"));
        if crate::focus::call(cuts, tr("Cut: new shapes cut out"))
            .on_hover_text(cut_hint)
            .clicked()
            && let Some(s) = self.shape.as_mut()
        {
            s.cut = true;
        }
        ui.separator();
        if ui
            .selectable_label(drawing.mirror().on, tr("Mirror line (M)"))
            .on_hover_text(tr(
                "Draw one half; the other is mirrored. Drag the line to move it.",
            ))
            .clicked()
        {
            self.toggle_mirror(document, note);
        }
        if small && let Some(s) = self.shape.as_mut() {
            ui.separator();
            let shown = ui.selectable_label(s.pieces_shown, tr("Pieces"));
            if shown
                .on_hover_text(tr("Show the pieces and the chosen one's settings"))
                .clicked()
            {
                s.pieces_shown = !s.pieces_shown;
            }
        }
    }

    /// The strip under the canvas: the box's four outputs, as it gives
    /// them with its settings now.
    fn what_it_gives(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        drawing: &Arc<Drawing>,
        document: &Document,
    ) {
        ui.painter().rect_filled(strip, 0.0, theme::HEADER);
        let (look, sheet) = self.shape_look(document);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            (
                drawing.key(),
                look.puff.to_bits(),
                look.top.to_bits(),
                look.outline.to_bits(),
                sheet.map(|o| (o.gap.to_bits(), o.turn)),
            )
                .hash(&mut h);
            h.finish()
        };
        let Some(s) = self.shape.as_mut() else { return };
        if s.textures.strip.as_ref().is_none_or(|t| t.0 != key) {
            let size = Size::nearest(STRIP_SIDE);
            // A leaf sheet (decision 0276) shows the cards laid out, as the
            // box gives them.
            let laid = sheet.map(|o| shapes::Sheet::of(drawing, o));
            let made = drawn_on(drawing, laid.as_ref(), size, look, 2);
            let ctx = ui.ctx();
            let images = [
                grey_image(STRIP_SIDE, made.mask.pixels()),
                grey_image(STRIP_SIDE, made.height.pixels()),
                grey_image(STRIP_SIDE, made.outline.pixels()),
                colour_image(STRIP_SIDE, made.colours.pixels()),
            ];
            let mut i = 0;
            let handles = images.map(|image| {
                i += 1;
                ctx.load_texture(
                    format!("shape_gives_{i}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            });
            s.textures.strip = Some((key, handles));
        }
        let mut ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(strip.shrink(8.0))
                .layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        ui.vertical(|ui| {
            ui.label(RichText::new(tr("What the box gives")).color(theme::TEXT_STRONG));
            help(
                ui,
                if sheet.is_some() {
                    tr(
                        "Laid out as a leaf sheet: each group, and pieces touching, a card of \
                         its own. Layout, Puff and Outline are in Attributes.",
                    )
                } else {
                    tr("Sharp at any texture size; Puff and Outline are in Attributes.")
                },
            );
        });
        if let Some((_, handles)) = &s.textures.strip {
            let side = (strip.height() - 36.0).max(32.0);
            for (handle, name) in
                handles
                    .iter()
                    .zip([tr("Mask"), tr("Height"), tr("Outline"), tr("Colours")])
            {
                ui.vertical(|ui| {
                    ui.add(egui::Image::new((handle.id(), egui::vec2(side, side))));
                    ui.label(RichText::new(name).color(theme::TEXT_WEAK).size(11.0));
                });
            }
        }
    }

    /// The open Shape box's settings in pixels at the strip's size, and
    /// its leaf sheet's when its Layout is Leaf sheet.
    fn shape_look(&self, document: &Document) -> (Look, Option<SheetOptions>) {
        let standard = (
            Look {
                puff: 0.0,
                top: 1.0,
                outline: 1.0,
            },
            None,
        );
        let Some((graph, node)) = self
            .current(document)
            .zip(self.shape.as_ref().map(|s| s.node))
        else {
            return standard;
        };
        let registry = self.registry_of(document);
        let Some(b) = graph.get(node) else {
            return standard;
        };
        let Some(info) = registry.get(&b.kind).map(|k| k.info()) else {
            return standard;
        };
        let values = b.settings.resolved(&info.settings);
        let px_per_cm = STRIP_SIDE as f32 / matgraph::real_size_cm(&registry, graph);
        let get = |key: &str| {
            info.settings
                .iter()
                .position(|s| s.key == key)
                .and_then(|i| match values.get(i) {
                    Some(SettingValue::Number(n)) => Some(*n),
                    _ => None,
                })
        };
        let value = |key: &str| {
            info.settings
                .iter()
                .position(|s| s.key == key)
                .and_then(|i| values.get(i))
        };
        let sheet = matches!(
            value("layout"),
            Some(SettingValue::Choice(c)) if *c == matgraph::boxes::drawn_shape::LEAF_SHEET
        )
        .then(|| SheetOptions {
            gap: get("gap").unwrap_or(SheetOptions::default().gap),
            turn: !matches!(value("turn"), Some(SettingValue::Switch(false))),
        });
        (
            Look {
                puff: get("puff").map_or(0.0, |cm| cm * px_per_cm),
                top: get("height").unwrap_or(1.0),
                outline: get("outline").map_or(1.0, |cm| (cm * px_per_cm).max(0.5)),
            },
            sheet,
        )
    }

    /// The note over the canvas, with its fixes as buttons.
    fn shape_note_overlay(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        document: &mut Document,
        note: &mut Option<String>,
    ) {
        let Some(shown) = self.shape.as_ref().and_then(|s| s.note.clone()) else {
            return;
        };
        let place = Rect::from_min_size(
            area.left_top() + egui::vec2(16.0, 16.0),
            egui::vec2(380.0, 140.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(place)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let mut chosen = None;
        let frame = egui::Frame::new()
            .fill(theme::PANEL)
            .stroke(egui::Stroke::new(1.0, crate::material::look::REFUSED))
            .inner_margin(10.0)
            .corner_radius(4.0)
            .show(&mut child, |ui| {
                ui.add(
                    egui::Label::new(RichText::new(&shown.reason).color(theme::TEXT_STRONG)).wrap(),
                );
                ui.horizontal_wrapped(|ui| {
                    for fix in &shown.fixes {
                        if ui.button(tr(fix.describe())).clicked() {
                            chosen = Some(*fix);
                        }
                    }
                });
            });
        if let Some(s) = self.shape.as_mut() {
            s.overlays.push(frame.response.rect);
        }
        if let Some(fix) = chosen {
            self.carry_out_note_fix(document, fix, note);
        }
    }

    /// The basic shapes list (B), where it was opened.
    fn basic_list(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        document: &mut Document,
        note: &mut Option<String>,
    ) {
        let Some((at, sides)) = self.shape.as_ref().and_then(|s| Some((s.list?, s.sides))) else {
            return;
        };
        let place = Rect::from_min_size(at, egui::vec2(170.0, 190.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(place)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let mut sides_now = sides;
        let mut chosen = None;
        let frame = egui::Frame::new()
            .fill(theme::PANEL)
            .stroke(egui::Stroke::new(1.0, theme::BORDER))
            .inner_margin(8.0)
            .corner_radius(4.0)
            .show(&mut child, |ui| {
                ui.label(RichText::new(tr("Basic shapes")).color(theme::TEXT_STRONG));
                for shape in [
                    Basic::Circle,
                    Basic::Square,
                    Basic::Polygon(sides),
                    Basic::Star(sides),
                ] {
                    if ui.button(tr(shape.name())).clicked() {
                        chosen = Some(shape);
                    }
                }
                crate::dialog::row(ui, tr("Sides"), |ui| {
                    ui.add(NumberField::new(&mut sides_now).range(shapes::basic::SIDES))
                        .on_hover_text(tr("Sides of a polygon, points of a star"))
                });
            });
        let alt = ui.input(|i| i.modifiers.alt);
        if let Some(s) = self.shape.as_mut() {
            s.overlays.push(frame.response.rect);
            s.sides = sides_now;
        }
        if let Some(shape) = chosen {
            let Some(s) = self.shape.as_mut() else { return };
            let view = s.view;
            let middle = view.on_canvas(area, at);
            let middle = if (0.0..=1.0).contains(&middle.x) && (0.0..=1.0).contains(&middle.y) {
                middle
            } else {
                Vec2::splat(0.5)
            };
            let kind = if s.cut != alt {
                PieceKind::Cut
            } else {
                PieceKind::Add
            };
            s.list = None;
            if matches!(s.tool, ShapeTool::Pen | ShapeTool::Select) {
                s.tool = ShapeTool::All;
            }
            self.add_piece(document, shape.path(middle, BASIC_RADIUS), kind, note);
        }
    }
}
