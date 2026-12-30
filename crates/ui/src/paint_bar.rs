//! The floating brush bar ([decision 0213](../../../docs/decisions/0213-paint-interface-overhaul.md)):
//! in Paint mode, the brush settings changed all the time float over the
//! top of the viewport, in the style of the viewport's own buttons: the
//! colour square (its picker a pop-up), the brush's name, Size, Flow,
//! Hardness and Spacing, and switches for Mirror, the pen's pressure and
//! smoothing. Research into texture painters found this in all of them:
//! the few numbers you change every minute sit over the view, not in a
//! panel.
//!
//! Its look follows the mockup ([decision 0226](../../../docs/decisions/0226-brush-bar-look.md)): the colour and a
//! second colour behind it, the brush's tip as a drop-down of the ready-made
//! brushes, the numbers as bars filled to their value (drag sideways to
//! change, click to type), and the switches as small icons.

use crate::attributes::{AttributesPanel, BrushSettings, MirrorAxis, PaintTool, SizeSpace};
use crate::focus::{InSight, WithKeys};
use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme;
use egui::accesskit::Role;
use egui::{
    Color32, Frame, Margin, Popup, PopupCloseBehavior, Pos2, Rect, RectAlign, RichText, Sense,
    Stroke, Ui, WidgetInfo, WidgetType, vec2,
};
use paint::BrushKind;

/// Accessible name of the colour square, which opens the colour picker.
pub(crate) const COLOUR_LABEL: &str = crate::text!("Brush colour");
/// Accessible names of the bar's switches.
pub(crate) const MIRROR_SWITCH: &str = crate::text!("Mirror painting switch");
pub(crate) const PEN_SWITCH: &str = crate::text!("Pen pressure switch");
pub(crate) const SMOOTHING_SWITCH: &str = crate::text!("Smoothing switch");
/// Accessible name of the second colour, behind the first.
pub(crate) const SECOND_COLOUR_LABEL: &str = crate::text!("Second colour");
/// Accessible name of the brush drop-down.
pub(crate) const BRUSH_LIST_LABEL: &str = crate::text!("Brush");
/// Accessible name of the bar itself.
pub(crate) const BAR_LABEL: &str = crate::text!("Brush bar");

/// How far the bar sits from the view's left and from under its header.
pub(crate) const INSET: f32 = 8.0;
/// Room left at the top for the view's name, drawn there by the view.
pub(crate) const NAME_ROOM: f32 = 22.0;
/// The gap above the bar on the Paint page, whose view has no menu line or
/// name (decision 0224).
pub(crate) const TOP_GAP: f32 = 8.0;
/// The colour square's side.
const SQUARE: f32 = 20.0;
/// How far the second colour sits behind and below the first.
const BEHIND: f32 = 6.0;
/// The width of the colour picker pop-up.
const PICKER_WIDTH: f32 = 290.0;

/// Draws the bar over the top left of the painting `area` (decision
/// 0215: the viewport and the UV Editor beside it), its top at `top`,
/// changing the brush in `attributes`.
pub(crate) fn show(
    ctx: &egui::Context,
    area: Rect,
    top: f32,
    attributes: &mut AttributesPanel,
    palettes: &[paint::palette::Palette],
    presets: &[crate::brush_bar::BrushPreset],
) {
    // The numbers and switches are the brush's: for a brush, and for a
    // shape drawn round with one.
    let brushes = match attributes.brush.tool {
        PaintTool::Brush => true,
        PaintTool::Shapes => attributes.brush.shape.lays.outlines(),
        PaintTool::Fill | PaintTool::Seams => false,
    };
    // The numbers as one group, or each on its own where that is too wide.
    let shown: [&[usize]; 2] = match brushes {
        true => [&[0, 1, 2], &[0, 10, 11, 12, 13, 2]],
        false => [&[0], &[0]],
    };
    floating(
        ctx,
        ("paint_bar", area, top, BAR_LABEL),
        shown,
        |ui, g| match g {
            0 => name_group(ui, attributes, palettes, presets),
            1 => numbers(ui, &mut attributes.brush, None),
            10.. => numbers(ui, &mut attributes.brush, Some(g - 10)),
            _ => switches(ui, &mut attributes.brush),
        },
    );
}

/// A floating brush bar (Paint mode's, and Sculpt mode's made the same,
/// decision 0311) over the top left of `area`, its top at `top`, named
/// `label` and kept by `id`: the `shown` groups (each drawn by `draw` in
/// the viewport buttons' look) in rows as wide as the area allows, so
/// narrow views get two or three.
///
/// Where the rows would hide too much of a small view, or a group is wider
/// than the whole of it, the smaller groups are shown instead (`shown`'s
/// second list), as many as take [`BAR_SHARE`] of the view's height; the
/// others come with the button at the end (decision 0370).
pub(crate) fn floating(
    ctx: &egui::Context,
    (id, area, top, label): (&'static str, Rect, f32, &'static str),
    shown: [&[usize]; 2],
    mut draw: impl FnMut(&mut Ui, usize),
) {
    let at = Pos2::new(area.left() + INSET, top);
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Middle)
        .fixed_pos(at)
        .constrain_to(area)
        .show(ctx, |ui| {
            let width = (area.width() - 2.0 * INSET).max(SQUARE * 4.0);
            // A frame's width is only known once drawn: each group's width
            // from the frame before decides the rows.
            let kept = |g: usize| egui::Id::new(id).with(("paint_bar_group", g));
            let wide = |ui: &Ui, groups: &[usize]| -> Vec<f32> {
                let of = |g: &usize| ui.ctx().data(|d| d.get_temp(kept(*g))).unwrap_or(0.0);
                groups.iter().map(of).collect()
            };
            let tall = (area.bottom() - top).max(0.0);
            let most = ((tall * BAR_SHARE + GAP) / (GROUP_HEIGHT + GAP))
                .floor()
                .max(1.0) as usize;
            let whole = wide(ui, shown[0]);
            let fits = |widths: &[f32]| {
                widths.iter().all(|w| *w <= width) && rows_of(widths, width, GAP).len() <= most
            };
            let split = !fits(&whole);
            let groups = shown[usize::from(split)];
            let widths = if split { wide(ui, groups) } else { whole };
            let mut rows = rows_of(&widths, width, GAP);
            // Whether some have to wait behind the button at the end, and
            // whether it was pressed.
            let folds = split && rows.len() > most;
            let open_id = egui::Id::new(id).with("the rest is open");
            let open = ui.ctx().data(|d| d.get_temp(open_id)).unwrap_or(false);
            if folds && !open {
                rows.truncate(most);
                let used = |row: &[usize]| row.iter().map(|k| widths[*k] + GAP).sum::<f32>();
                while let Some(row) = rows.last_mut()
                    && row.len() > 1
                    && used(row) + MORE > width
                {
                    row.pop();
                }
            }
            let last = rows.len().saturating_sub(1);
            // (All of it scrolls, where even the whole view is too low.)
            let room = (tall - GROUP_HEIGHT - 3.0 * GAP).max(GROUP_HEIGHT);
            let mut all = |ui: &mut Ui| {
                ui.vertical(|ui| {
                    crate::focus::one_stop(ui, "bar", |ui| {
                        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                        for (at, row) in rows.iter().enumerate() {
                            ui.horizontal(|ui| {
                                for k in row {
                                    let drawn = group(ui, |ui| draw(ui, groups[*k]));
                                    if (drawn - widths[*k]).abs() > 0.5 {
                                        let id = kept(groups[*k]);
                                        ui.ctx().data_mut(|d| d.insert_temp(id, drawn));
                                        ui.ctx().request_discard("the brush bar's rows");
                                    }
                                }
                                if folds && at == last && the_rest(ui, open) {
                                    ui.ctx().data_mut(|d| d.insert_temp(open_id, !open));
                                }
                            });
                        }
                    });
                })
                .response
            };
            let response = match folds && open {
                true => {
                    egui::ScrollArea::vertical()
                        .max_height(room)
                        .show_in_sight(ui, |ui| all(ui))
                        .inner
                }
                false => all(ui),
            };
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(BAR_PLACE), response.rect));
            crate::focus::part_at(ui, response.rect, Role::Toolbar, tr(label));
        });
}

/// How much of a view's height the brush bar may take without being asked.
const BAR_SHARE: f32 = 0.35;
/// How tall a group is.
const GROUP_HEIGHT: f32 = 36.0;
/// Room for the button at the end of a bar that doesn't show all.
const MORE: f32 = 30.0;
/// The accessible name of that button.
pub(crate) const REST_LABEL: &str = crate::text!("The rest of the brush bar");

/// The button at the end of a bar that has no room for all of it, which
/// brings the rest and puts it away again. Whether it was clicked.
fn the_rest(ui: &mut Ui, open: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(MORE, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, tr(REST_LABEL)));
    let fill = match open || response.hovered() {
        true => theme::HOVER,
        false => theme::PALETTE,
    };
    let edge = Stroke::new(1.0, theme::BORDER);
    ui.painter()
        .rect(rect, 5.0, fill, edge, egui::StrokeKind::Inside);
    crate::overflow::sign(ui.painter(), rect);
    response.on_hover_text(tr(REST_LABEL)).clicked()
}

/// Where the last drawn brush bar is kept, see [`below`].
pub(crate) const BAR_PLACE: &str = "brush_bar_place";

/// A height for something written at `at`, `width` wide: `at`'s, or just
/// under the brush bar when that reaches over it (in a narrow view the bar
/// has two or three rows).
pub(crate) fn below(ctx: &egui::Context, at: Pos2, width: f32) -> f32 {
    let bar = ctx.data(|d| d.get_temp::<Rect>(egui::Id::new(BAR_PLACE)));
    match bar {
        Some(bar) if bar.left() < at.x + width && bar.right() > at.x && bar.top() <= at.y => {
            at.y.max(bar.bottom() + GAP)
        }
        _ => at.y,
    }
}

/// The gap between groups, across and between rows.
const GAP: f32 = 6.0;

/// Groups of `widths` in rows no wider than `width` (`gap` apart), in
/// order; a group wider than the whole width gets a row of its own.
fn rows_of(widths: &[f32], width: f32, gap: f32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    for (i, w) in widths.iter().enumerate() {
        match rows.last_mut() {
            Some(row) if used + gap + w <= width => {
                row.push(i);
                used += gap + w;
            }
            _ => {
                rows.push(vec![i]);
                used = *w;
            }
        }
    }
    rows
}

/// The colour squares (for tools that paint a colour) and the brush.
fn name_group(
    ui: &mut Ui,
    attributes: &mut AttributesPanel,
    palettes: &[paint::palette::Palette],
    presets: &[crate::brush_bar::BrushPreset],
) {
    let seams = attributes.brush.tool == PaintTool::Seams;
    let shapes = attributes.brush.tool == PaintTool::Shapes;
    let fill = attributes.brush.tool == PaintTool::Fill;
    if !seams && (fill || attributes.brush.brush.kind == BrushKind::Paint) {
        colour_squares(ui, attributes, palettes);
    }
    if shapes {
        shape_group(ui, attributes, presets);
    } else if seams {
        // Blend seams paints no colour of its own (decision 0293).
        ui.label(RichText::new(tr("Blend seams")).color(theme::TEXT))
            .on_hover_text(tr("The tool in use"));
    } else if fill {
        let name = if attributes.brush.bucket {
            tr("Fill the layer")
        } else {
            tr("Polygon fill")
        };
        ui.label(RichText::new(name).color(theme::TEXT))
            .on_hover_text(tr("The tool in use"));
    } else {
        brush_list(ui, attributes, presets);
    }
}

/// The Shapes tool: which shape, the brush of its outline, and while one
/// waits the buttons that lay it and drop it.
fn shape_group(
    ui: &mut Ui,
    attributes: &mut AttributesPanel,
    presets: &[crate::brush_bar::BrushPreset],
) {
    use crate::attributes::shape_rows::{kind_buttons, waiting_buttons};
    ui.scope(|ui| kind_buttons(ui, &mut attributes.brush.shape.kind));
    if attributes.brush.shape.lays.outlines() {
        brush_list(ui, attributes, presets);
    }
    if attributes.shape_waits
        && let Some(asked) = waiting_buttons(ui)
    {
        attributes.shape_asked = Some(asked);
    }
}

/// A brush's small picture: its dab, or what it does for one that changes
/// what is painted.
fn picture(
    ui: &Ui,
    centre: Pos2,
    (kind, brush): (paint::BrushKind, &paint::Brush),
    tip: Option<fileio::preset::TipRef>,
    (pictures, own): (
        &mut crate::brush_pictures::BrushPictures,
        &[std::sync::Arc<sculpt::Alpha>],
    ),
) {
    match crate::brush_bar::effect_icon(kind) {
        Some(icon) => {
            let at = Rect::from_center_size(centre, vec2(16.0, 16.0));
            crate::icons::paint(ui.painter(), at, icon, theme::TEXT);
        }
        None => {
            let dab = pictures.dab(ui.ctx(), brush, (tip, own));
            let at = Rect::from_center_size(centre, vec2(20.0, 20.0));
            crate::brush_pictures::draw(ui.painter(), dab, at);
        }
    }
}

/// The brush: its picture, the ready-made brush it matches (or the tool's
/// name) and a drop-down of the ready-made and kept brushes.
fn brush_list(
    ui: &mut Ui,
    attributes: &mut AttributesPanel,
    presets: &[crate::brush_bar::BrushPreset],
) {
    let settings = &mut attributes.brush;
    let pictures = &mut attributes.brush_pictures;
    let own = attributes.sculpt.own_alphas.as_deref().unwrap_or_default();
    let chosen = presets.iter().find(|p| p.matches(settings));
    let name = chosen.map_or_else(
        || crate::attributes::kind_name(settings.brush.kind).to_string(),
        |p| p.name.clone(),
    );
    let response = ui
        .add(egui::Button::new(
            RichText::new(format!("      {name}  ⏷")).color(theme::TEXT),
        ))
        .on_hover_text(tr(
            "The brush: click for the ready-made brushes and those you kept. All of them \
             are in the shelf under the views too",
        ));
    crate::focus::tell_choice(&response, true, tr(BRUSH_LIST_LABEL), &name);
    let at = response.rect.left_center() + vec2(14.0, 0.0);
    let shown = (settings.brush.kind, &settings.brush);
    picture(ui, at, shown, settings.picture, (&mut *pictures, own));
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .align(RectAlign::BOTTOM_START)
        .gap(6.0)
        .width(LIST_WIDTH)
        .frame(
            Frame::new()
                .fill(theme::PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(6.0)
                .inner_margin(Margin::symmetric(6, 6))
                .shadow(ui.visuals().popup_shadow),
        )
        .show_with_keys(|ui| {
            ui.set_width(LIST_WIDTH - 12.0);
            egui::ScrollArea::vertical()
                // (Room for all that come with the app.)
                .max_height(560.0)
                .show_in_sight(ui, |ui| {
                    for preset in presets {
                        let on = preset.matches(settings);
                        let row = ui.add(
                            egui::Button::selectable(on, format!("      {}", preset.name))
                                .min_size(vec2(LIST_WIDTH - 24.0, 24.0)),
                        );
                        let at = row.rect.left_center() + vec2(14.0, 0.0);
                        let shown = (preset.kind(), &preset.brush());
                        picture(ui, at, shown, preset.picture, (&mut *pictures, own));
                        if row.clicked() {
                            preset.apply(settings);
                            ui.close();
                        }
                    }
                });
        });
}

/// The brush drop-down's width.
const LIST_WIDTH: f32 = 200.0;

/// One floating group, in the viewport buttons' look; returns its width.
pub(crate) fn group(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> f32 {
    Frame::new()
        .fill(theme::PALETTE)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(5.0)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                add(ui);
            });
        })
        .response
        .rect
        .width()
}

/// The brush's colour as a square, with a second colour behind it (as in
/// painting programs): a click on the first opens the colour picker under
/// it, a click on the second swaps them.
fn colour_squares(
    ui: &mut Ui,
    attributes: &mut AttributesPanel,
    palettes: &[paint::palette::Palette],
) {
    let (both, _) = ui.allocate_exact_size(vec2(SQUARE + BEHIND, SQUARE + BEHIND), Sense::hover());
    let rect = Rect::from_min_size(both.min, vec2(SQUARE, SQUARE));
    let back = Rect::from_min_size(both.min + vec2(BEHIND, BEHIND), vec2(SQUARE, SQUARE));
    // The second colour, behind: only its edges below and to the right
    // of the front square show, and those are what take the click.
    let below = Rect::from_min_max(egui::pos2(back.min.x, rect.max.y), back.max);
    let right = Rect::from_min_max(
        egui::pos2(rect.max.x, back.min.y),
        egui::pos2(back.max.x, rect.max.y),
    );
    let behind = ui.interact(below, ui.id().with("second_colour"), Sense::click());
    behind.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(SECOND_COLOUR_LABEL)));
    let beside = ui.interact(right, ui.id().with("second_colour_right"), Sense::click());
    // (The same colour's other edge.)
    crate::focus::quiet(&beside);
    let behind = behind.union(beside);
    let [r2, g2, b2, _] = attributes.brush.second_color;
    ui.painter()
        .rect_filled(back, 3.0, Color32::from_rgb(r2, g2, b2));
    ui.painter().rect_stroke(
        back,
        3.0,
        Stroke::new(1.0, theme::TEXT_WEAK),
        egui::StrokeKind::Outside,
    );
    if behind
        .on_hover_text(tr("The second colour: click to swap it with the brush's"))
        .clicked()
    {
        attributes.brush.swap_colours();
    }
    let response = ui.interact(rect, ui.id().with("first_colour"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(COLOUR_LABEL)));
    let [r, g, b, _] = attributes.brush.brush.color;
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, Color32::from_rgb(r, g, b));
    let edge = if response.hovered() {
        theme::TEXT_STRONG
    } else {
        theme::TEXT_WEAK
    };
    painter.rect_stroke(rect, 3.0, Stroke::new(1.5, edge), egui::StrokeKind::Outside);
    let response = response.on_hover_text(tr(
        "The brush's colour: click to choose another. P picks the colour under the mouse",
    ));
    let mut popup = Popup::from_toggle_button_response(&response);
    // Opened from the shelf (a double-click there): once the click is over,
    // or the pop-up would take it for a click outside and shut at once.
    let clicking = ui.input(|i| i.pointer.any_click() || i.pointer.any_released());
    if attributes.open_colour_picker && !clicking {
        attributes.open_colour_picker = false;
        popup = popup.open_memory(egui::SetOpenCommand::Bool(true));
    }
    popup
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .align(RectAlign::BOTTOM_START)
        .gap(8.0)
        .width(PICKER_WIDTH)
        .frame(
            Frame::new()
                .fill(theme::PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(6.0)
                .inner_margin(Margin::symmetric(10, 10))
                .shadow(ui.visuals().popup_shadow),
        )
        .show_with_keys(|ui| {
            ui.set_width(PICKER_WIDTH - 20.0);
            let mut colour = [r, g, b];
            attributes.colour.show(
                ui,
                &mut colour,
                palettes,
                Some(&mut attributes.picking),
                &mut attributes.palette_requests,
                false,
            );
            attributes.brush.brush.color = [colour[0], colour[1], colour[2], 255];
        });
}

/// How a number is shown and typed in its bar: times `scale`, with
/// `suffix` and `decimals`.
#[derive(Clone, Copy)]
pub(crate) struct Shown {
    pub(crate) scale: f32,
    pub(crate) suffix: &'static str,
    pub(crate) decimals: usize,
    /// Whether the bar fills by the square root of its share, so small
    /// values (a small brush) get most of its width; dragging it changes
    /// the value by a share of itself, so small and large brushes both
    /// change at a steady, gentle pace.
    pub(crate) eased: bool,
    /// Whether it is the brush's size: while it is dragged, the brush's
    /// circle shows in the middle of the 3D view.
    pub(crate) size: bool,
}

/// How much a dragged eased number grows for each point the mouse moves
/// right (shrinks moving left): about twice as big over 90 points.
const EASED_PER_POINT: f32 = 0.008;

/// The frame the brush's size bar was last dragged, kept in the egui
/// context for the 3D view to show the brush's circle.
fn size_dragged_id() -> egui::Id {
    egui::Id::new("brush_size_dragged")
}

/// Whether the brush's size bar is being dragged (this frame or the
/// last): the 3D view then shows the brush's circle in its middle.
pub(crate) fn size_being_dragged(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<u64>(size_dragged_id()))
        .is_some_and(|frame| frame + 1 >= now)
}

/// The width of a number's bar.
const FIELD_WIDTH: f32 = 84.0;
/// Its height.
const FIELD_HEIGHT: f32 = 20.0;

/// A number as a bar filled to its share of `range`, its value on the
/// right (decision 0226): drag sideways to change it (Shift for finer
/// steps), click to type it. Named `label` for screen readers and tests.
pub(crate) fn fill_field(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    (low, high): (f32, f32),
    shown: Shown,
) -> egui::Response {
    let id = ui.id().with(("fill_field", label));
    let typing = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if typing {
        let mut typed = *value * shown.scale;
        let begins = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(id.with("focus")))
            .unwrap_or(true);
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("focus"), false));
        let response = ui.add_sized(
            vec2(FIELD_WIDTH, FIELD_HEIGHT),
            NumberField::new(&mut typed)
                .range(low * shown.scale..=high * shown.scale)
                .speed(0.0)
                .max_decimals(shown.decimals)
                .suffix(shown.suffix)
                // The old number selected, as in every other field.
                .take_keyboard(begins),
        );
        // Afterwards the keyboard is on the bar again.
        if let Some(bar) = ui.ctx().data(|d| d.get_temp(id.with("bar"))) {
            crate::focus::then_to(ui.ctx(), response.id, bar);
        }
        if response.changed() {
            *value = (typed / shown.scale).clamp(low, high);
        }
        if response.lost_focus() || !response.has_focus() && response.clicked_elsewhere() {
            ui.ctx().data_mut(|d| {
                d.insert_temp(id, false);
                d.insert_temp(id.with("focus"), true);
            });
        }
        return named(response, label);
    }
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(FIELD_WIDTH, FIELD_HEIGHT), Sense::click_and_drag());
    let bar = response.id;
    ui.ctx().data_mut(|d| d.insert_temp(id.with("bar"), bar));
    let span = (high - low).max(1e-6);
    let share = |v: f32| {
        let t = ((v - low) / span).clamp(0.0, 1.0);
        if shown.eased { t.sqrt() } else { t }
    };
    let unshare = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        low + span * if shown.eased { t * t } else { t }
    };
    // A press that slips no further than a click may changes nothing: a
    // hand that shakes can click it too (F-506). From there on it follows
    // the mouse.
    let before = f64::from(*value);
    // A screen reader's own keys for "more", "less" and a number.
    if let Some(asked) = asked_for(ui, response.id, *value, (low, high), shown) {
        *value = asked;
        response.mark_changed();
    }
    if response.dragged() {
        let dx = response.drag_delta().x;
        if dx != 0.0 {
            let fine = if ui.input(|i| i.modifiers.shift) {
                0.1
            } else {
                1.0
            };
            *value = if shown.eased {
                // A share of itself, from at least a small step above the
                // least (so 0 can grow).
                let floor = low.max(span * 1e-3);
                (value.max(floor) * (dx * EASED_PER_POINT * fine).exp()).clamp(low, high)
            } else {
                unshare(share(*value) + dx / (FIELD_WIDTH * 2.0) * fine)
            };
        }
    }
    if let Some(old) = crate::number_field::held(&mut response, &[before]) {
        *value = old.first().map_or(*value, |old| *old as f32);
    }
    if shown.size && response.is_pointer_button_down_on() {
        let frame = ui.ctx().cumulative_frame_nr();
        ui.ctx()
            .data_mut(|d| d.insert_temp(size_dragged_id(), frame));
        ui.ctx().request_repaint();
    }
    if response.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id, true));
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    let filled = Rect::from_min_max(
        rect.min,
        egui::pos2(rect.left() + rect.width() * share(*value), rect.bottom()),
    );
    painter.rect_filled(filled, 3.0, theme::FIELD_FILL);
    let edge = if response.hovered() || response.dragged() {
        theme::TEXT_WEAK
    } else {
        theme::BORDER
    };
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let text = shown_text(*value, shown);
    painter.text(
        rect.right_center() - vec2(6.0, 0.0),
        egui::Align2::RIGHT_CENTER,
        text,
        egui::FontId::proportional(12.0),
        theme::TEXT_STRONG,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let response = named(response, label);
    tell_number(&response, *value, (low, high), shown);
    response
}

/// How far one step of a screen reader's "more" goes in a number: about a
/// twentieth of an eased one's own size, a hundredth of the others' range.
fn step(value: f32, (low, high): (f32, f32), shown: Shown) -> f32 {
    let least = 10_f32.powi(-(shown.decimals as i32)) / shown.scale;
    let step = if shown.eased {
        value * 0.05
    } else {
        (high - low) * 0.01
    };
    step.max(least)
}

/// The value a screen reader or another helper asks this frame for the
/// number `id`, which is `value` now.
fn asked_for(ui: &Ui, id: egui::Id, value: f32, range: (f32, f32), shown: Shown) -> Option<f32> {
    use egui::accesskit::{Action, ActionData};
    let asked = ui.input(|i| {
        let count = |action| i.num_accesskit_action_requests(id, action) as f32;
        let steps = count(Action::Increment) - count(Action::Decrement);
        let to = i
            .accesskit_action_requests(id, Action::SetValue)
            .filter_map(|request| match request.data {
                Some(ActionData::NumericValue(n)) => Some(n as f32 / shown.scale),
                _ => None,
            })
            .last();
        let stepped = (steps != 0.0).then(|| value + steps * step(value, range, shown));
        to.or(stepped)
    })?;
    asked
        .is_finite()
        .then(|| asked.clamp(range.0, range.1))
        .filter(|asked| *asked != value)
}

/// Tells the number `value` as it is shown, its ends, and that it can be
/// set.
fn tell_number(response: &egui::Response, value: f32, range: (f32, f32), shown: Shown) {
    use egui::accesskit::Action;
    let scaled = |v: f32| f64::from(v * shown.scale);
    let step = step(value, range, shown);
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_value(shown_text(value, shown));
        node.set_numeric_value(scaled(value));
        node.set_min_numeric_value(scaled(range.0));
        node.set_max_numeric_value(scaled(range.1));
        node.set_numeric_value_step(scaled(step));
        node.add_action(Action::SetValue);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    });
}

/// `value` as its bar writes it: "35%", "4.0 cm".
fn shown_text(value: f32, shown: Shown) -> String {
    format!("{:.*}{}", shown.decimals, value * shown.scale, shown.suffix)
}

/// Size, Flow, Hardness and Spacing, as bars filled to their value; or
/// `only` one of them, by its place.
fn numbers(ui: &mut Ui, settings: &mut BrushSettings, only: Option<usize>) {
    if only.is_none_or(|n| n == 0) {
        size(ui, settings);
    }
    strengths(ui, settings, only);
}

/// The brush's size, measured as its settings say.
fn size(ui: &mut Ui, settings: &mut BrushSettings) {
    weak(ui, tr("Size"));
    let size_help = tr(
        "The brush's radius: drag sideways or click to type. [ and ] change it, as does \
         Ctrl + right drag (sideways). Measured on screen, on the object or on the texture: \
         Size space in the Paint tab",
    );
    match settings.size_space {
        SizeSpace::Object => {
            let (low, high) = crate::attributes::brush_rows::SURFACE_RADIUS;
            let shown = Shown {
                scale: 1.0,
                suffix: " cm",
                decimals: 1,
                eased: true,
                size: true,
            };
            fill_field(
                ui,
                tr("Brush size on the surface"),
                &mut settings.surface_radius,
                (low, high),
                shown,
            )
        }
        SizeSpace::Texture => {
            let (low, high) = crate::attributes::brush_rows::TEXTURE_RADIUS;
            let shown = Shown {
                scale: 1.0,
                suffix: tr(" texels"),
                decimals: 0,
                eased: true,
                size: true,
            };
            fill_field(
                ui,
                tr("Brush size on the texture"),
                &mut settings.texture_radius,
                (low, high),
                shown,
            )
        }
        SizeSpace::Viewport => {
            let range = paint::brush::RADIUS_RANGE;
            let shown = Shown {
                scale: 1.0,
                suffix: " px",
                decimals: 0,
                eased: true,
                size: true,
            };
            fill_field(
                ui,
                tr("Brush size on screen"),
                &mut settings.brush.radius,
                (*range.start(), *range.end()),
                shown,
            )
        }
    }
    .on_hover_text(size_help);
}

/// Flow, Hardness and Spacing.
fn strengths(ui: &mut Ui, settings: &mut BrushSettings, only: Option<usize>) {
    let percent = Shown {
        scale: 100.0,
        suffix: "%",
        decimals: 0,
        eased: false,
        size: false,
    };
    let brush = &mut settings.brush;
    let eased = Shown {
        eased: true,
        ..percent
    };
    for (at, (name, label, value, range, help)) in [
        (
            tr("Flow"),
            tr("Brush flow"),
            &mut brush.flow,
            (0.0, 1.0),
            tr(
                "How much paint one stroke lays on. Ctrl + left drag (sideways) changes it; up \
                and down it turns the brush, or leans growing leaves further out",
            ),
        ),
        (
            tr("Hardness"),
            tr("Brush hardness"),
            &mut brush.hardness,
            (0.0, 1.0),
            tr(
                "100% has a crisp edge, 0% fades from the middle. Ctrl + right drag (up and \
                down) changes it",
            ),
        ),
        (
            tr("Spacing"),
            tr("Brush spacing"),
            &mut brush.spacing,
            (0.01, 4.0),
            tr(
                "The gap between the brush's dabs, as a share of its width: small for smooth \
                lines",
            ),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        if only.is_some_and(|n| n != at + 1) {
            continue;
        }
        weak(ui, name);
        // Spacing reaches 400%, but is mostly small: the bar eases.
        let shown = if range.1 > 1.0 { eased } else { percent };
        fill_field(ui, label, value, range, shown).on_hover_text(help);
    }
    settings.brush = settings.brush.clamped();
}

/// A switch as a small icon (decision 0226), with `text` after it when
/// given: lit in the accent colour when on.
pub(crate) fn icon_switch(
    ui: &mut Ui,
    icon: crate::icons::Icon,
    text: Option<&str>,
    on: bool,
) -> egui::Response {
    let galley = text.map(|t| {
        ui.painter().layout_no_wrap(
            t.to_string(),
            egui::FontId::proportional(12.0),
            Color32::WHITE,
        )
    });
    let width = 24.0 + galley.as_ref().map_or(0.0, |g| g.size().x + 4.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click());
    let accent = theme::accent(ui.ctx()).colors();
    let fill = if on {
        accent.fill
    } else if response.hovered() {
        theme::HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    let ink = if on { Color32::WHITE } else { theme::TEXT };
    let icon_rect = Rect::from_center_size(rect.left_center() + vec2(12.0, 0.0), vec2(16.0, 16.0));
    crate::icons::paint(ui.painter(), icon_rect, icon, ink);
    if let Some(galley) = galley {
        ui.painter().galley_with_override_text_color(
            egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
            galley,
            ink,
        );
    }
    response
}

/// The Mirror, Pen and Smoothing switches, as icons.
fn switches(ui: &mut Ui, settings: &mut BrushSettings) {
    let mirror = icon_switch(
        ui,
        crate::icons::Icon::Symmetry,
        Some(settings.mirror_axis.name()),
        settings.mirror_on,
    )
    .on_hover_text(tr(
        "Mirror painting: paint the other side of the object too, across its own axis \
         through its pivot. L turns it on and off; the arrow beside it chooses the axis",
    ));
    let mirror = switch_named(mirror, settings.mirror_on, MIRROR_SWITCH);
    if mirror.clicked() {
        settings.mirror_on = !settings.mirror_on;
    }
    let axes = egui::ComboBox::from_id_salt("paint_bar_mirror_axis")
        .selected_text("")
        .width(14.0)
        .show_ui(ui, |ui| {
            for axis in MirrorAxis::ALL {
                if ui
                    .selectable_label(settings.mirror_axis == axis, axis.described())
                    .clicked()
                {
                    settings.mirror_axis = axis;
                    settings.mirror_on = true;
                }
            }
        })
        .response;
    crate::focus::tell_choice(
        &axes,
        true,
        tr("Mirror axis"),
        settings.mirror_axis.described(),
    );
    let pen = icon_switch(
        ui,
        crate::icons::Icon::PaintPen,
        None,
        settings.size_pressure.on,
    )
    .on_hover_text(tr(
        "Pen pressure: press harder for a bigger brush. The curve and the least size are \
         in the Paint tab",
    ));
    let pen = switch_named(pen, settings.size_pressure.on, PEN_SWITCH);
    if pen.clicked() {
        settings.size_pressure.on = !settings.size_pressure.on;
    }
    let smooth = icon_switch(
        ui,
        crate::icons::Icon::PaintSmoothing,
        None,
        settings.smoothing_on,
    )
    .on_hover_text(tr(
        "Smoothing: the brush trails the mouse on a string, for steady lines. D turns it on \
         and off; how much is in the Paint tab",
    ));
    let smooth = switch_named(smooth, settings.smoothing_on, SMOOTHING_SWITCH);
    if smooth.clicked() {
        settings.smoothing_on = !settings.smoothing_on;
    }
}

/// Names a switch for screen readers (and tests), with whether it's on.
pub(crate) fn switch_named(
    response: egui::Response,
    on: bool,
    label: &'static str,
) -> egui::Response {
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, tr(label)));
    response
}

/// A name in the bar, quieter than the values.
pub(crate) fn weak(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::TEXT_WEAK));
}

/// Names a field for screen readers (and tests).
fn named(response: egui::Response, label: &str) -> egui::Response {
    let label = label.to_string();
    response.widget_info(move || WidgetInfo::labeled(WidgetType::DragValue, true, &label));
    response
}

/// Where the bar would be drawn in `view`: for a quick check that a
/// point is under it.
#[cfg(test)]
pub(crate) fn origin(view: Rect, header: f32) -> Pos2 {
    Pos2::new(view.left() + INSET, view.top() + header + NAME_ROOM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_fill_rows_in_order() {
        // All fit: one row.
        assert_eq!(
            rows_of(&[100.0, 300.0, 150.0], 600.0, 6.0),
            vec![vec![0, 1, 2]]
        );
        // The last moves down.
        assert_eq!(
            rows_of(&[100.0, 300.0, 150.0], 450.0, 6.0),
            vec![vec![0, 1], vec![2]]
        );
        // Too narrow for any two: one each, even one wider than the view.
        assert_eq!(
            rows_of(&[100.0, 300.0, 150.0], 120.0, 6.0),
            vec![vec![0], vec![1], vec![2]]
        );
        // Widths not known yet (the first frame): all on one row.
        assert_eq!(rows_of(&[0.0, 0.0, 0.0], 300.0, 6.0), vec![vec![0, 1, 2]]);
        assert!(rows_of(&[], 300.0, 6.0).is_empty());
    }

    #[test]
    fn the_bar_starts_under_the_view_name() {
        let view = Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(800.0, 600.0));
        let at = origin(view, 26.0);
        assert_eq!(at, Pos2::new(18.0, 68.0));
        assert!(view.contains(at));
    }
}
