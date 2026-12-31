//! The colour picker in the Attributes panel in Paint mode ([decision 0183](../../../../docs/decisions/0183-colour.md)),
//! after the one in Nodelit (the project lead's choice): a hue ring
//! around a saturation and value square, or sliders; the new colour
//! beside the one before; its lightness for a value check; picking from
//! the views (P); the project's palettes; and the colour as hex and RGB.

use super::{label, section};
use crate::focus::{RightClickMenu, WithKeys};
use crate::number_field::{NumberField, NumberSlider};
use crate::text::tr;
use crate::theme;
use egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use paint::palette::{Palette, from_hex, from_hsv, hex, lightness, to_hsv};
use std::f32::consts::TAU;

/// Side of the wheel, in points (kept small: the project lead found the
/// mockup's too big).
const WHEEL: f32 = 128.0;

/// Width of the hue ring.
const RING: f32 = 14.0;

/// Width of the column beside the wheel (the swatches, lightness and
/// Pick).
const SIDE_COLUMN: f32 = 90.0;

/// Side of a palette swatch.
const SWATCH: f32 = 18.0;

/// Accessible name of the wheel, and the label tests look for.
pub(crate) const WHEEL_LABEL: &str = crate::text!("Colour wheel");

/// How the colour is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PickerMode {
    /// The hue ring and the saturation and value square.
    #[default]
    Wheel,
    /// Hue, saturation and value sliders.
    Sliders,
}

/// The picker's state, kept between frames.
#[derive(Debug, Clone)]
pub(crate) struct ColourPicker {
    pub(crate) mode: PickerMode,
    /// The colour as hue, saturation and value: kept so the hue stays put
    /// while the colour is grey or black.
    hsv: [f32; 3],
    /// The colour `hsv` was made from, to notice changes from elsewhere.
    seen: [u8; 3],
    /// The colour last painted with, shown beside the new one (set when
    /// a stroke begins).
    pub(crate) before: [u8; 3],
    /// What the ring or square drag is moving.
    dragging: Option<WheelPart>,
    /// The hex field's text while it is typed in.
    hex_text: Option<String>,
    /// The palette shown, by its place in the project's list.
    pub(crate) palette: usize,
}

impl Default for ColourPicker {
    fn default() -> Self {
        let colour = [227, 170, 102];
        Self {
            mode: PickerMode::Wheel,
            hsv: to_hsv(colour),
            seen: colour,
            before: colour,
            dragging: None,
            hex_text: None,
            palette: 0,
        }
    }
}

/// The part of the wheel a drag moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WheelPart {
    Ring,
    Square,
}

/// What the picker asks of the workbench.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PaletteRequest {
    /// Replace the project's palettes (one undo step), labelled.
    Set(Vec<Palette>, &'static str),
    /// Read a palette file into the project.
    Import,
    /// Write the shown palette to a file.
    Export(usize),
}

impl ColourPicker {
    /// Draws the picker for `colour`, changing it. `palettes` are the
    /// project's; changes to them go to `requests`. `picking` is whether
    /// the eyedropper is waiting for a click; the button toggles it.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        colour: &mut [u8; 3],
        palettes: &[Palette],
        mut picking: Option<&mut bool>,
        requests: &mut Vec<PaletteRequest>,
        with_palettes: bool,
    ) {
        if *colour != self.seen {
            // Changed elsewhere (picked, a swatch, a key): follow it.
            self.set_from(*colour);
        }
        section(ui, tr("Colour"));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.mode, PickerMode::Wheel, tr("Wheel"));
            ui.selectable_value(&mut self.mode, PickerMode::Sliders, tr("Sliders"));
        });
        let start = *colour;
        // Beside the wheel when the panel is wide enough, else under it.
        let side_by_side = ui.available_width() >= WHEEL + SIDE_COLUMN + 12.0;
        let mut body = |ui: &mut Ui| {
            match self.mode {
                PickerMode::Wheel => self.wheel(ui),
                PickerMode::Sliders => self.sliders(ui),
            }
            ui.vertical(|ui| {
                self.swatches(ui, colour);
                ui.label(
                    egui::RichText::new(crate::trf!(
                        "Lightness {:.0}%",
                        lightness(from_hsv(self.hsv)) * 100.0
                    ))
                    .small()
                    .color(theme::TEXT_WEAK),
                )
                .on_hover_text(tr(
                    "How light the colour looks, without its hue: a value check. Shapes read \
                     well when their lights and shades differ in lightness, not only in hue",
                ));
                if let Some(picking) = picking.as_deref_mut() {
                    let button = ui.add(egui::Button::selectable(*picking, tr("Pick (P)")));
                    crate::workbench::screen_picking::note_button(ui.ctx(), button.rect);
                    let button = button.on_hover_text(tr(
                        "Then click on the model or in the UV Editor to take the colour shown \
                         there. P picks under the mouse at once. Or hold this button, drag to \
                         any spot on any screen, and let go",
                    ));
                    if button.clicked() {
                        *picking = !*picking;
                    }
                }
            });
        };
        // The same ids either way, so a click lands while the panel's
        // width changes.
        ui.push_id("colour_picker_body", |ui| {
            if side_by_side {
                ui.horizontal(|ui| body(ui));
            } else {
                ui.vertical(|ui| body(ui));
            }
        });
        let made = from_hsv(self.hsv);
        if made != start && *colour == start {
            *colour = made;
        }
        self.numbers(ui, colour);
        // The palettes are in the brush shelf's Colours tab when the brush
        // bar shows (decision 0213).
        if with_palettes {
            self.palettes(ui, colour, palettes, requests);
        }
        if from_hsv(self.hsv) != *colour {
            self.set_from(*colour);
        }
        self.seen = *colour;
    }

    /// Takes `colour` as the picker's, keeping the hue when it has none.
    fn set_from(&mut self, colour: [u8; 3]) {
        let [h, s, v] = to_hsv(colour);
        let keep_hue = s <= 0.0 || v <= 0.0;
        let keep_sat = v <= 0.0;
        self.hsv = [
            if keep_hue { self.hsv[0] } else { h },
            if keep_sat { self.hsv[1] } else { s },
            v,
        ];
        self.seen = colour;
        // The hex being typed may have given it: go on typing then (three
        // digits are a colour already).
        self.hex_text = (self.hex_text.take()).filter(|t| from_hex(t) == Some(colour));
    }

    /// The hue ring around the saturation and value square.
    fn wheel(&mut self, ui: &mut Ui) {
        let (rect, mut response) = ui.allocate_exact_size(vec2(WHEEL, WHEEL), Sense::drag());
        let before = self.hsv.map(f64::from);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Image, true, tr(WHEEL_LABEL))
        });
        crate::focus::tell_about(&response, crate::colour_words::named(from_hsv(self.hsv)));
        let centre = rect.center();
        let outer = WHEEL / 2.0;
        let inner = outer - RING;
        let side = inner * std::f32::consts::SQRT_2 - 6.0;
        let square = Rect::from_center_size(centre, vec2(side, side));
        if let Some(at) = response.interact_pointer_pos() {
            if response.drag_started() || self.dragging.is_none() {
                let d = at.distance(centre);
                self.dragging = if d >= inner - 2.0 && d <= outer + 4.0 {
                    Some(WheelPart::Ring)
                } else if square.expand(4.0).contains(at) {
                    Some(WheelPart::Square)
                } else {
                    None
                };
            }
            match self.dragging {
                Some(WheelPart::Ring) => {
                    let v = at - centre;
                    self.hsv[0] = (v.y.atan2(v.x) / TAU).rem_euclid(1.0);
                }
                Some(WheelPart::Square) => {
                    let s = ((at.x - square.left()) / square.width()).clamp(0.0, 1.0);
                    let v = 1.0 - ((at.y - square.top()) / square.height()).clamp(0.0, 1.0);
                    self.hsv[1] = s;
                    self.hsv[2] = v;
                }
                None => {}
            }
        }
        if !response.dragged() && !response.drag_started() {
            self.dragging = None;
        }
        // Esc puts the colour back as it was before the drag.
        if let Some(old) = crate::number_field::held(&mut response, &before) {
            for (part, old) in self.hsv.iter_mut().zip(old) {
                *part = old as f32;
            }
        }
        let painter = ui.painter_at(rect.expand(2.0));
        // The ring, in small quads round the circle.
        let mut ring = Mesh::default();
        let steps = 96;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let angle = t * TAU;
            let (sin, cos) = angle.sin_cos();
            let c = to_color(from_hsv([t, 1.0, 1.0]));
            ring.colored_vertex(centre + vec2(cos, sin) * inner, c);
            ring.colored_vertex(centre + vec2(cos, sin) * outer, c);
            if i > 0 {
                let n = ring.vertices.len() as u32;
                ring.add_triangle(n - 4, n - 3, n - 2);
                ring.add_triangle(n - 3, n - 1, n - 2);
            }
        }
        painter.add(Shape::mesh(ring));
        // The square: white to the hue across, to black down, in a grid
        // so the colours blend as they should.
        let hue = from_hsv([self.hsv[0], 1.0, 1.0]);
        let mut grid = Mesh::default();
        let cells = 8;
        for j in 0..=cells {
            for i in 0..=cells {
                let s = i as f32 / cells as f32;
                let v = 1.0 - j as f32 / cells as f32;
                let c = from_hsv([self.hsv[0], s, v]);
                grid.colored_vertex(
                    pos2(
                        square.left() + s * square.width(),
                        square.top() + (1.0 - v) * square.height(),
                    ),
                    to_color(c),
                );
            }
        }
        let row = cells + 1;
        for j in 0..cells {
            for i in 0..cells {
                let a = (j * row + i) as u32;
                grid.add_triangle(a, a + 1, a + row as u32);
                grid.add_triangle(a + 1, a + row as u32 + 1, a + row as u32);
            }
        }
        painter.add(Shape::mesh(grid));
        // The marks: on the ring at the hue, in the square at the colour.
        let (sin, cos) = (self.hsv[0] * TAU).sin_cos();
        let on_ring = centre + vec2(cos, sin) * (inner + RING / 2.0);
        mark(&painter, on_ring, 6.0, to_color(hue));
        let in_square = pos2(
            square.left() + self.hsv[1] * square.width(),
            square.top() + (1.0 - self.hsv[2]) * square.height(),
        );
        mark(&painter, in_square, 5.0, to_color(from_hsv(self.hsv)));
    }

    /// Hue, saturation and value sliders.
    fn sliders(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            ui.set_width(WHEEL);
            for (i, name) in [tr("Hue"), tr("Saturation"), tr("Value")]
                .iter()
                .enumerate()
            {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(*name).small());
                    let mut percent = self.hsv[i] * if i == 0 { 360.0 } else { 100.0 };
                    let range = if i == 0 { 0.0..=360.0 } else { 0.0..=100.0 };
                    let response = ui.add(
                        NumberSlider::new(&mut percent, range)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, *name)
                    });
                    if response.changed() {
                        self.hsv[i] = percent / if i == 0 { 360.0 } else { 100.0 };
                    }
                });
            }
        });
    }

    /// The new colour over the one before; clicking Before takes it back.
    fn swatches(&mut self, ui: &mut Ui, colour: &mut [u8; 3]) {
        let width = SIDE_COLUMN - 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
        let painter = ui.painter_at(rect);
        let new = Rect::from_min_size(rect.min, vec2(width, 24.0));
        let old = Rect::from_min_size(rect.min + vec2(0.0, 24.0), vec2(width, 16.0));
        let now = from_hsv(self.hsv);
        for (area, c, text) in [(new, now, tr("New")), (old, self.before, tr("Before"))] {
            painter.rect_filled(area, 0.0, to_color(c));
            let ink = if lightness(c) > 0.5 {
                Color32::from_gray(30)
            } else {
                Color32::from_gray(225)
            };
            painter.text(
                area.left_center() + vec2(6.0, 0.0),
                egui::Align2::LEFT_CENTER,
                text,
                egui::FontId::proportional(11.0),
                ink,
            );
        }
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, theme::TEXT_WEAK),
            egui::StrokeKind::Inside,
        );
        let back = ui.interact(old, ui.id().with("colour_before"), Sense::click());
        back.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Colour before"))
        });
        crate::focus::tell_about(&back, crate::colour_words::named(self.before));
        if back
            .on_hover_text(tr("The colour last painted with: click to go back to it"))
            .clicked()
        {
            *colour = self.before;
        }
    }

    /// The colour as hex and as red, green and blue, with a copy button.
    fn numbers(&mut self, ui: &mut Ui, colour: &mut [u8; 3]) {
        ui.horizontal_wrapped(|ui| {
            let mut text = self.hex_text.clone().unwrap_or_else(|| hex(*colour));
            let response = ui.add(
                egui::TextEdit::singleline(&mut text)
                    .desired_width(64.0)
                    .char_limit(7),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, tr("Colour as hex"))
            });
            crate::focus::tell_about(&response, crate::colour_words::in_words(*colour));
            if response.changed() {
                if let Some(c) = from_hex(&text) {
                    *colour = c;
                }
                self.hex_text = Some(text);
            }
            if response.lost_focus() {
                self.hex_text = None;
            }
            for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
                ui.label(egui::RichText::new(name).small().color(theme::TEXT_WEAK));
                let mut value = colour[i];
                let response = ui.add(NumberField::new(&mut value).range(0..=255));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::DragValue,
                        true,
                        crate::trf!("{} {}", tr("Colour"), name),
                    )
                });
                if response.changed() {
                    colour[i] = value;
                }
            }
            if ui
                .small_button(tr("Copy"))
                .on_hover_text(tr("Copy the colour as hex"))
                .clicked()
            {
                ui.ctx().copy_text(hex(*colour));
            }
        });
    }

    /// The project's palettes: one shown, its swatches (click to use, + to
    /// add the colour, right click for a menu), and the palette menu.
    fn palettes(
        &mut self,
        ui: &mut Ui,
        colour: &mut [u8; 3],
        palettes: &[Palette],
        requests: &mut Vec<PaletteRequest>,
    ) {
        if self.palette >= palettes.len() {
            self.palette = 0;
        }
        ui.horizontal_wrapped(|ui| {
            label(
                ui,
                tr("Palette"),
                tr(
                    "Colours kept with the project. Click a swatch to use it, + to add the \
                    colour, right click a swatch to take it out",
                ),
            );
            let shown = palettes
                .get(self.palette)
                .map_or_else(|| tr("None yet").to_string(), |p| p.name.clone());
            egui::ComboBox::from_id_salt("colour_palette")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (i, p) in palettes.iter().enumerate() {
                        ui.selectable_value(&mut self.palette, i, &p.name);
                    }
                    ui.separator();
                    if ui.button(tr("New palette")).clicked() {
                        let mut all = palettes.to_vec();
                        let name = free_palette_name(palettes);
                        all.push(Palette::new(name));
                        self.palette = all.len() - 1;
                        requests.push(PaletteRequest::Set(all, crate::text!("Add a palette")));
                    }
                    if ui.button(tr("Import palette…")).clicked() {
                        requests.push(PaletteRequest::Import);
                    }
                    if !palettes.is_empty() {
                        if ui.button(tr("Export palette…")).clicked() {
                            requests.push(PaletteRequest::Export(self.palette));
                        }
                        if ui.button(tr("Delete palette")).clicked() {
                            let mut all = palettes.to_vec();
                            all.remove(self.palette);
                            self.palette = 0;
                            requests
                                .push(PaletteRequest::Set(all, crate::text!("Delete a palette")));
                        }
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            if let Some(palette) = palettes.get(self.palette) {
                for (i, c) in palette.colours.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(SWATCH, SWATCH), Sense::click());
                    ui.painter().rect_filled(rect, 2.0, to_color(*c));
                    if *c == *colour {
                        ui.painter().rect_stroke(
                            rect,
                            2.0,
                            Stroke::new(2.0, Color32::WHITE),
                            egui::StrokeKind::Outside,
                        );
                    }
                    let name = crate::colour_words::named(*c);
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name)
                    });
                    let response = response.on_hover_text(name);
                    let picked = palette_colour_menu(&response, *c);
                    if response.clicked() || picked == Some(ColourPick::Use) {
                        *colour = *c;
                    }
                    if picked == Some(ColourPick::TakeOut) {
                        let mut all = palettes.to_vec();
                        all[self.palette].colours.remove(i);
                        requests.push(PaletteRequest::Set(
                            all,
                            crate::text!("Remove a colour from a palette"),
                        ));
                    }
                }
            }
            if ui
                .small_button("+")
                .on_hover_text(tr("Add the colour to the palette"))
                .clicked()
            {
                let mut all = palettes.to_vec();
                if all.is_empty() {
                    all.push(Palette::new(tr("Palette")));
                    self.palette = 0;
                }
                let palette = &mut all[self.palette];
                if palette.colours.len() < paint::palette::MAX_COLOURS {
                    palette.colours.push(*colour);
                    requests.push(PaletteRequest::Set(
                        all,
                        crate::text!("Add a colour to a palette"),
                    ));
                }
            }
        });
    }
}

/// The menu of a palette's colour, `colour`, called by a right click, or a
/// finger held on it: a finger that is slow no longer takes the colour out.
pub(crate) fn palette_colour_menu(
    response: &egui::Response,
    colour: [u8; 3],
) -> Option<ColourPick> {
    let mut picked = None;
    response.right_click_menu(|ui| {
        ui.set_min_width(crate::dialog::MENU_WIDTH);
        ui.label(egui::RichText::new(crate::colour_words::named(colour)).color(theme::TEXT_WEAK));
        if ui.button(tr(USE_COLOUR)).clicked() {
            picked = Some(ColourPick::Use);
            ui.close();
        }
        if ui.button(tr(TAKE_COLOUR_OUT)).clicked() {
            picked = Some(ColourPick::TakeOut);
            ui.close();
        }
    });
    picked
}

/// What was picked in a palette colour's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColourPick {
    /// Paint with it.
    Use,
    /// Take it out of the palette.
    TakeOut,
}

/// The entries of a palette colour's menu.
pub(crate) const USE_COLOUR: &str = crate::text!("Use this colour");
/// See [`USE_COLOUR`].
pub(crate) const TAKE_COLOUR_OUT: &str = crate::text!("Take it out of the palette");

/// A name for a new palette: "Palette", or "Palette 2"... if taken.
pub(crate) fn free_palette_name(palettes: &[Palette]) -> String {
    let base = tr("Palette");
    let taken = |n: &str| palettes.iter().any(|p| p.name == n);
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| base.to_string())
}

pub(crate) fn to_color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A round mark at `at`, filled with `fill`, ringed white and black so it
/// shows on any colour.
fn mark(painter: &egui::Painter, at: Pos2, radius: f32, fill: Color32) {
    painter.circle_filled(at, radius, fill);
    painter.circle_stroke(at, radius, Stroke::new(2.0, Color32::WHITE));
    painter.circle_stroke(at, radius + 1.5, Stroke::new(1.0, Color32::BLACK));
}

/// How wide a colour swatch's picker opens.
const SWATCH_PICKER_WIDTH: f32 = 320.0;

/// The swatch waiting for a colour picked on the model or the UV Editor
/// (its Pick button was clicked), kept in the egui context.
fn pick_target_id() -> egui::Id {
    egui::Id::new("swatch_pick_target")
}

/// A colour picked for a swatch, and which one, until it takes it.
fn picked_id() -> egui::Id {
    egui::Id::new("swatch_picked")
}

/// Whether a swatch's Pick is waiting for a click on the model: the
/// workbench then picks for it instead of for the brush.
pub(crate) fn swatch_pick_waiting(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Option<egui::Id>>(pick_target_id()))
        .flatten()
        .is_some()
}

/// Hands `colour` to the swatch waiting for a pick, if there is one;
/// whether one took it (the brush's colour then stays as it was).
pub(crate) fn deliver_swatch_pick(ctx: &egui::Context, colour: [u8; 3]) -> bool {
    let Some(target) = ctx
        .data_mut(|d| d.remove_temp::<Option<egui::Id>>(pick_target_id()))
        .flatten()
    else {
        return false;
    };
    ctx.data_mut(|d| d.insert_temp(picked_id(), Some((target, colour))));
    true
}

/// Whether the pick waiting is for the swatch `id`.
pub(crate) fn swatch_pick_waits_for(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data(|d| d.get_temp::<Option<egui::Id>>(pick_target_id()))
        .flatten()
        == Some(id)
}

/// Has the next click on the model or the UV Editor pick for `id`: a
/// swatch, or a button that takes it itself ([`take_swatch_pick`]).
pub(crate) fn wait_for_swatch_pick(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.insert_temp(pick_target_id(), Some(id)));
}

/// The colour picked for `id`, if one was, taken.
pub(crate) fn take_swatch_pick(ctx: &egui::Context, id: egui::Id) -> Option<[u8; 3]> {
    let (_, colour) = ctx
        .data(|d| d.get_temp::<Option<(egui::Id, [u8; 3])>>(picked_id()))
        .flatten()
        .filter(|(target, _)| *target == id)?;
    ctx.data_mut(|d| d.remove_temp::<Option<(egui::Id, [u8; 3])>>(picked_id()));
    Some(colour)
}

/// Opens the picker of the swatch `id`, which shows `colour`.
pub(crate) fn open_swatch(ctx: &egui::Context, id: egui::Id, colour: [u8; 3]) {
    set_before(ctx, id, colour);
    egui::Popup::open_id(ctx, id);
}

/// Before, in the picker of the swatch `id`, is `colour` from now on.
fn set_before(ctx: &egui::Context, id: egui::Id, colour: [u8; 3]) {
    let mut picker: ColourPicker = ctx
        .data_mut(|d| d.get_temp(id.with("picker")))
        .unwrap_or_default();
    picker.before = colour;
    ctx.data_mut(|d| d.insert_temp(id.with("picker"), picker));
}

/// Stops a swatch's Pick that's waiting (Esc, another tool).
pub(crate) fn cancel_swatch_pick(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<Option<egui::Id>>(pick_target_id()));
}

/// A colour swatch that opens the app's colour picker under it, as the
/// brush's colour square does (a layer's colours, a gradient's ends):
/// the same picker everywhere, with its hex field, Before and lightness.
/// Whether `colour` changed.
pub(crate) fn swatch(ui: &mut Ui, id: egui::Id, colour: &mut [u8; 4], label: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(40.0, 18.0), egui::Sense::click());
    let shown = egui::Color32::from_rgb(colour[0], colour[1], colour[2]);
    ui.painter().rect_filled(rect, 3.0, shown);
    ui.painter().rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    let label = label.to_string();
    response.widget_info(move || {
        egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, &label)
    });
    crate::focus::tell_value(
        &response,
        crate::colour_words::named([colour[0], colour[1], colour[2]]),
    );
    crate::focus::tell_opener(id, &response);
    let mut changed = false;
    // A colour picked on the model for this swatch (its Pick button).
    if let Some(rgb) = take_swatch_pick(ui.ctx(), id)
        && rgb != [colour[0], colour[1], colour[2]]
    {
        *colour = [rgb[0], rgb[1], rgb[2], colour[3]];
        changed = true;
    }
    // Opening it: Before is the colour it had then (a review found it
    // showed a colour from long ago).
    if response.clicked() {
        set_before(ui.ctx(), id, [colour[0], colour[1], colour[2]]);
    }
    egui::Popup::from_response(&response)
        .id(id)
        .open_memory(response.clicked().then_some(egui::SetOpenCommand::Toggle))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_with_keys(|ui| {
            // As wide as the brush's picker, so the wheel is easy to use.
            ui.set_width(SWATCH_PICKER_WIDTH);
            let mut picker: ColourPicker = ui
                .ctx()
                .data_mut(|d| d.get_temp(id.with("picker")))
                .unwrap_or_default();
            let mut rgb = [colour[0], colour[1], colour[2]];
            let mut none = Vec::new();
            // Pick, as on the brush's picker (a review found the swatch had
            // none): the next click on the model or the UV Editor takes its
            // colour for this swatch, not the brush.
            let waiting = ui
                .ctx()
                .data(|d| d.get_temp::<Option<egui::Id>>(pick_target_id()))
                .flatten();
            let mut picking = waiting == Some(id);
            picker.show(ui, &mut rgb, &[], Some(&mut picking), &mut none, false);
            if picking && waiting != Some(id) {
                wait_for_swatch_pick(ui.ctx(), id);
            } else if !picking && waiting == Some(id) {
                cancel_swatch_pick(ui.ctx());
            }
            if rgb != [colour[0], colour[1], colour[2]] {
                *colour = [rgb[0], rgb[1], rgb[2], colour[3]];
                changed = true;
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp(id.with("picker"), picker));
        });
    changed
}
