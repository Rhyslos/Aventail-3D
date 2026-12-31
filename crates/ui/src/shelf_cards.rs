//! The shelf's cards and its Materials, Smart masks and Stencils tabs
//! ([decision 0229](../../../docs/decisions/0229-the-shelf.md)), as the
//! mockup draws them: a small square picture with the name under it, the
//! chosen one outlined in the accent colour.

use crate::focus::{self, InSight, RightClickMenu};
use crate::paint_layers::{ShelfAsk, material_kind_name, smart_kind_hint, smart_kind_name};
use crate::text::tr;
use crate::theme;
use egui::{Color32, Painter, Rect, Response, RichText, Sense, Ui, vec2};
use paint::{MaterialFill, MaterialKind, SmartKind};

/// A card's size: the picture and the name under it.
pub(crate) const CARD: egui::Vec2 = vec2(76.0, 70.0);
/// The picture's side.
pub(crate) const PICTURE: f32 = 46.0;

/// One card called `name` (accessible as `label`), its picture drawn by
/// `draw` in the square it's given.
pub(crate) fn card(
    ui: &mut Ui,
    name: &str,
    label: String,
    chosen: bool,
    draw: impl FnOnce(&Painter, Rect),
) -> Response {
    card_with(ui, (name, label), chosen, vec2(PICTURE, PICTURE), draw)
}

/// A [`card`] called `name` (accessible as `label`) whose picture is
/// `size`.
pub(crate) fn card_with(
    ui: &mut Ui,
    (name, label): (&str, String),
    chosen: bool,
    size: egui::Vec2,
    draw: impl FnOnce(&Painter, Rect),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(CARD, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            chosen,
            label.clone(),
        )
    });
    let painter = ui.painter_at(rect);
    let accent = theme::accent(ui.ctx()).colors();
    if response.hovered() {
        painter.rect_filled(rect, 4.0, theme::TEXT_WEAK.gamma_multiply(0.12));
    }
    let picture = Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 4.0 + size.y / 2.0),
        size,
    );
    painter.rect_filled(picture, 4.0, ui.visuals().extreme_bg_color);
    draw(&painter.with_clip_rect(picture), picture);
    let edge = if chosen {
        egui::Stroke::new(2.0, accent.light)
    } else {
        egui::Stroke::new(1.0, theme::BORDER)
    };
    painter.rect_stroke(picture, 4.0, edge, egui::StrokeKind::Outside);
    painter.text(
        egui::pos2(rect.center().x, rect.bottom() - 9.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(10.5),
        if chosen {
            theme::TEXT_STRONG
        } else {
            theme::TEXT
        },
    );
    response.on_hover_text(name)
}

/// Lays `cards` out in a row that scrolls sideways.
pub(crate) fn row(ui: &mut Ui, id: &str, cards: impl FnOnce(&mut Ui)) {
    sideways(ui, id, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        cards(ui);
    });
}

/// A row of cards that scrolls sideways, kept by `id`; or as many rows as
/// they need, where the shelf stands beside the view in a small window or is
/// lower than a card (decision 0370). The shelf then scrolls down as a
/// whole: a row of its own would keep every scroll to itself, so that the
/// cards' lower halves could never be brought up. For `Tab` they are one
/// stop, with the arrows between them.
pub(crate) fn sideways(ui: &mut Ui, id: &str, cards: impl FnOnce(&mut Ui)) {
    let low = ui.available_height() < CARD.y;
    if low || stands(ui) {
        ui.horizontal_wrapped(|ui| focus::one_stop(ui, "cards", cards));
        return;
    }
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .show_in_sight(ui, |ui| {
            ui.horizontal(|ui| focus::one_stop(ui, "cards", cards));
        });
}

/// Whether the shelf stands beside the view rather than lying under it.
fn stands(ui: &Ui) -> bool {
    ui.available_width() < 600.0 && ui.available_height() > 1.6 * CARD.y
}

/// A note under the header, in the weak colour.
fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(theme::TEXT_WEAK));
}

/// One of the project's material graphs, as the shelf lists it
/// (decision 0261): its id, name, and whether it follows the model (uses
/// the From the model boxes: a smart material).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GraphCard {
    pub(crate) id: matgraph::GraphId,
    pub(crate) name: String,
    pub(crate) follows_model: bool,
}

/// The project's graphs as the shelf and the Paint layers panel list
/// them.
pub(crate) fn graph_cards(doc: &scene::Document) -> Vec<GraphCard> {
    let registry = doc.scene().graphs().registry().clone();
    let registry = &*registry;
    doc.scene()
        .graphs()
        .iter()
        .map(|(id, g)| GraphCard {
            id,
            name: g.name().to_string(),
            follows_model: matgraph::model::uses_model(registry, g),
        })
        .collect()
}

/// The graph mark (decision 0261): two boxes joined by a wire, the
/// whole-material green, as on the node canvas. Drawn on a graph card's
/// picture and on a graph fill layer's.
pub(crate) fn graph_mark(painter: &Painter, rect: Rect) {
    let wire = crate::material::look::kind_colour(matgraph::ValueKind::Material);
    let at = |x: f32, y: f32| rect.min + vec2(rect.width() * x, rect.height() * y);
    let left = Rect::from_min_max(at(0.1, 0.18), at(0.42, 0.5));
    let right = Rect::from_min_max(at(0.58, 0.5), at(0.9, 0.82));
    let width = (rect.width() / 16.0).max(1.0);
    let from = egui::pos2(left.right(), left.center().y);
    let to = egui::pos2(right.left(), right.center().y);
    let bend = (to.x - from.x) * 0.6;
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [from, from + vec2(bend, 0.0), to - vec2(bend, 0.0), to],
        false,
        Color32::TRANSPARENT,
        egui::Stroke::new(width, wire),
    ));
    for b in [left, right] {
        painter.rect_filled(b, width, theme::PANEL);
        painter.rect_stroke(
            b,
            width,
            egui::Stroke::new(width.max(1.0), theme::TEXT),
            egui::StrokeKind::Inside,
        );
    }
}

/// The Materials tab: a card per ready-made material, then one per
/// material graph of the project (decision 0261). A click adds a
/// material layer of that kind, or a graph fill running that graph,
/// above the chosen layer.
pub(crate) fn materials(
    ui: &mut Ui,
    graphs: &[GraphCard],
    lead: impl FnOnce(&mut Ui),
) -> Option<ShelfAsk> {
    ui.horizontal_wrapped(|ui| {
        lead(ui);
        note(
            ui,
            tr("Click one to lay it over the object, above the chosen layer."),
        );
    });
    let mut asked = None;
    row(ui, "shelf_materials", |ui| {
        for kind in MaterialKind::ALL {
            let name = material_kind_name(kind);
            let response = card(
                ui,
                name,
                crate::trf!("{} {}", tr("Material"), name),
                false,
                |p, r| {
                    material_picture(p, r, kind);
                },
            );
            if response.clicked() {
                asked = Some(ShelfAsk::Material(kind));
            }
        }
        // The project's graphs: those that follow the model are smart
        // materials (moss in the crevices, worn edges).
        for graph in graphs {
            let hint = if graph.follows_model {
                tr("A material graph that follows the model: its curvature, occlusion and the like")
            } else {
                tr("A material graph, laid over the object at its real-world size")
            };
            let response = card(
                ui,
                &graph.name,
                crate::trf!("{} {}", tr("Graph"), graph.name),
                false,
                |p, r| {
                    p.rect_filled(r, 4.0, theme::FIELD);
                    graph_mark(p, r.shrink(6.0));
                    if graph.follows_model {
                        // A small dot: follows the model.
                        p.circle_filled(
                            r.right_top() + vec2(-6.0, 6.0),
                            3.5,
                            crate::material::look::kind_colour(matgraph::ValueKind::Material),
                        );
                    }
                },
            )
            .on_hover_text(hint);
            if response.clicked() {
                asked = Some(ShelfAsk::Graph(graph.id));
            }
        }
    });
    if graphs.is_empty() {
        note(
            ui,
            tr(
                "Material graphs made in the Material mode are listed here too, to lay on as a graph fill.",
            ),
        );
    }
    asked
}

/// A material's picture: its two colours in bands, as its pattern.
pub(crate) fn material_picture(painter: &Painter, rect: Rect, kind: MaterialKind) {
    let fill = MaterialFill::of(kind);
    let [r, g, b, _] = fill.colour;
    let [r2, g2, b2, _] = fill.second;
    painter.rect_filled(rect, 4.0, Color32::from_rgb(r, g, b));
    let second = Color32::from_rgb(r2, g2, b2);
    match kind {
        // Fine streaks one way.
        MaterialKind::Metal => {
            for i in 0..12 {
                let y = rect.top() + 2.0 + i as f32 * 3.8;
                painter.hline(rect.x_range(), y, egui::Stroke::new(1.0, second));
            }
        }
        // Grain along it.
        MaterialKind::Wood => {
            for i in 0..6 {
                let x = rect.left() + 4.0 + i as f32 * 8.0;
                painter.line_segment(
                    [
                        egui::pos2(x, rect.top()),
                        egui::pos2(x + 4.0, rect.bottom()),
                    ],
                    egui::Stroke::new(2.0, second),
                );
            }
        }
        // Blotches.
        MaterialKind::Stone => {
            for (dx, dy, radius) in [
                (12.0, 12.0, 6.0),
                (32.0, 18.0, 8.0),
                (18.0, 34.0, 7.0),
                (36.0, 38.0, 4.0),
            ] {
                painter.circle_filled(rect.min + vec2(dx, dy), radius, second);
            }
        }
        // One colour, a faint sheen.
        MaterialKind::Paint => {
            painter.rect_filled(
                Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() * 0.35)),
                4.0,
                Color32::from_white_alpha(18),
            );
        }
    }
}

/// The Smart masks tab: a card per kind. A click gives the chosen layer
/// a smart mask of that kind (or, with no layer, adds a fill shown
/// through one).
pub(crate) fn smart_masks(ui: &mut Ui, lead: impl FnOnce(&mut Ui)) -> Option<ShelfAsk> {
    ui.horizontal_wrapped(|ui| {
        lead(ui);
        note(
            ui,
            tr("Click one to give the chosen layer that smart mask."),
        );
    });
    let mut asked = None;
    row(ui, "shelf_smart_masks", |ui| {
        for kind in SmartKind::ALL {
            let name = smart_kind_name(kind);
            let response = card(
                ui,
                name,
                crate::trf!("{} {}", tr("Smart mask"), name),
                false,
                |p, r| {
                    smart_picture(p, r, kind);
                },
            );
            if response.on_hover_text(smart_kind_hint(kind)).clicked() {
                asked = Some(ShelfAsk::SmartMask(kind));
            }
        }
    });
    asked
}

/// A smart mask's picture: a box with white where it would show.
pub(crate) fn smart_picture(painter: &Painter, rect: Rect, kind: SmartKind) {
    let white = Color32::from_gray(230);
    let grey = Color32::from_gray(90);
    let shape = rect.shrink(9.0);
    painter.rect_filled(shape, 2.0, grey);
    match kind {
        SmartKind::Edges => {
            painter.rect_stroke(
                shape,
                2.0,
                egui::Stroke::new(3.0, white),
                egui::StrokeKind::Inside,
            );
        }
        SmartKind::Cavities => {
            painter.vline(
                shape.center().x,
                shape.y_range(),
                egui::Stroke::new(3.0, white),
            );
            painter.hline(
                shape.x_range(),
                shape.center().y,
                egui::Stroke::new(3.0, white),
            );
        }
        SmartKind::FacingUp => {
            painter.rect_filled(
                Rect::from_min_size(shape.min, vec2(shape.width(), 8.0)),
                2.0,
                white,
            );
        }
        SmartKind::Height => {
            painter.rect_filled(
                Rect::from_min_size(shape.min, vec2(shape.width(), shape.height() * 0.55)),
                2.0,
                white,
            );
        }
        SmartKind::Wear => {
            for i in 0..5 {
                let x = shape.left() + 2.0 + i as f32 * 6.0;
                painter.line_segment(
                    [egui::pos2(x, shape.top()), egui::pos2(x + 3.0, shape.top())],
                    egui::Stroke::new(3.0, white),
                );
                painter.line_segment(
                    [
                        egui::pos2(shape.right(), x - shape.left() + shape.top()),
                        egui::pos2(shape.right(), x - shape.left() + shape.top() + 3.0),
                    ],
                    egui::Stroke::new(3.0, white),
                );
            }
        }
        SmartKind::Dirt => {
            painter.rect_filled(
                Rect::from_min_max(egui::pos2(shape.left(), shape.bottom() - 9.0), shape.max),
                2.0,
                Color32::from_rgb(120, 98, 72),
            );
        }
        SmartKind::Rust => {
            for (dx, dy, radius) in [(5.0, 5.0, 4.0), (22.0, 8.0, 3.0), (8.0, 22.0, 3.5)] {
                painter.circle_filled(
                    shape.min + vec2(dx, dy),
                    radius,
                    Color32::from_rgb(160, 72, 30),
                );
            }
        }
    }
}

/// The Tips tab ([decision 0349](../../../docs/decisions/0349-better-brushes.md)):
/// the pictures a brush can stamp, those made in code and the person's own
/// (right-click to take one out), and a card to add one. A click paints with
/// it.
pub(crate) fn tips(
    ui: &mut Ui,
    settings: &mut crate::attributes::BrushSettings,
    sculpt: &mut crate::sculpt_tab::SculptSettings,
    lead: impl FnOnce(&mut Ui),
) {
    use fileio::preset::TipRef;
    let all = crate::attributes::form_rows::every_picture(sculpt);
    let stamping = settings.brush.tip == paint::Tip::Picture;
    let chosen = settings.picture.filter(|_| stamping);
    ui.horizontal_wrapped(|ui| {
        lead(ui);
        let of = chosen.and_then(|p| p.find(&all));
        let text = match of.as_deref() {
            Some(alpha) => crate::trf!(
                "{}: {}",
                crate::sculpt_tab::alpha_name(alpha),
                crate::sculpt_tab::alpha_help(alpha)
            ),
            None => tr(
                "Click a picture to stamp it with the brush: white lays paint, black none. Roundness, \
                 Angle and Varies from dab to dab, in the Paint tab, do the rest",
            )
            .to_string(),
        };
        note(ui, &text);
    });
    row(ui, "shelf_tips", |ui| {
        // First, so it is in sight however many there are.
        let add = card(ui, tr("Add…"), tr(ADD_TIP).to_string(), false, |p, r| {
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "+",
                egui::FontId::proportional(24.0),
                theme::TEXT_WEAK,
            );
        })
        .on_hover_text(tr(
            "Add a picture of your own (PNG, JPEG, TGA or BMP): its light parts lay paint, its \
             dark and see-through parts none. It's kept for every project, and is on Sculpt \
             mode's Alphas tab too",
        ));
        if add.clicked() {
            sculpt.alpha_asked = true;
        }
        for alpha in &all {
            let this = TipRef::of(alpha);
            let name = crate::sculpt_tab::alpha_name(alpha).to_string();
            let texture = crate::sculpt_tab::alpha_picture(ui.ctx(), alpha);
            let response = card(
                ui,
                &name,
                crate::trf!("{} {}", tr("Tip"), name),
                chosen == Some(this),
                |p, r| crate::brush_pictures::draw(p, texture, r.shrink(2.0)),
            )
            .on_hover_text(crate::sculpt_tab::alpha_help(alpha));
            if response.clicked() {
                settings.take_picture(this);
            }
            if alpha.made().is_none() {
                response.right_click_menu(|ui| {
                    if ui.button(tr("Take out of your pictures")).clicked() {
                        sculpt.alpha_forget = Some(alpha.name().to_string());
                        ui.close();
                    }
                });
            }
        }
    });
}

/// The accessible name of the Tips tab's card that adds one.
pub(crate) const ADD_TIP: &str = crate::text!("Add a brush tip of your own");

/// What a click in the Stencils tab asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StencilClick {
    /// Choose a picture file.
    Choose,
    /// Paint with the picture: the projection brush.
    Use,
    /// Paint through it with any brush, or no longer (decision 0353).
    Through,
    /// Lay it on the model where it lies over the view, as a decal.
    Decal,
}

/// The accessible names of the cards that say what the picture is used for.
pub(crate) const THROUGH_CARD: &str = crate::text!("Paint through it");
pub(crate) const DECAL_CARD: &str = crate::text!("Lay as a decal");

/// The Stencils tab: the picture over the views, if one is chosen, what to
/// use it for, and a card to choose one. `projecting` and `through` say what
/// it is used for now.
pub(crate) fn stencils(
    ui: &mut Ui,
    picture: Option<(&str, Option<egui::TextureId>)>,
    (projecting, through): (bool, bool),
    lead: impl FnOnce(&mut Ui),
) -> Option<StencilClick> {
    ui.horizontal_wrapped(|ui| {
        lead(ui);
        note(
            ui,
            tr(
                "A picture laid over the views: paint its colours onto the model with the \
                 projection brush (3), paint through it with any brush, or lay it on the model as \
                 a decal.",
            ),
        );
    });
    let mut click = None;
    row(ui, "shelf_stencils", |ui| {
        if let Some((name, texture)) = picture {
            let response = card(
                ui,
                name,
                crate::trf!("{} {}", tr("Stencil"), name),
                projecting,
                |p, r| match texture {
                    Some(id) => {
                        p.image(
                            id,
                            r.shrink(2.0),
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    None => {
                        crate::icons::paint(
                            p,
                            r.shrink(12.0),
                            crate::icons::Icon::PaintProjection,
                            theme::TEXT,
                        );
                    }
                },
            );
            if response
                .on_hover_text(tr("Paint with this picture (the projection brush)"))
                .clicked()
            {
                click = Some(StencilClick::Use);
            }
            let uses = [
                (
                    THROUGH_CARD,
                    StencilClick::Through,
                    through,
                    crate::text!(
                        "A stencil: whichever brush you paint with, the picture's light parts let \
                         the paint through and its dark parts stop it. Click again to stop"
                    ),
                ),
                (
                    DECAL_CARD,
                    StencilClick::Decal,
                    false,
                    crate::text!(
                        "Lay the picture on the model as a sticker, where it lies over the view. \
                         It is a layer: move, turn and size it whenever you like"
                    ),
                ),
            ];
            for (label, asks, on, hint) in uses {
                let drawn = |p: &egui::Painter, r: Rect| match (asks, texture) {
                    // The picture on a white edge, as a sticker has.
                    (StencilClick::Decal, Some(id)) => {
                        let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        p.rect_filled(r.shrink(9.0), 3.0, Color32::WHITE);
                        p.image(id, r.shrink(12.0), whole, Color32::WHITE);
                    }
                    _ => {
                        let icon = crate::icons::Icon::PaintMode;
                        crate::icons::paint(p, r.shrink(12.0), icon, theme::TEXT);
                    }
                };
                let response = card(ui, tr(label), tr(label).to_string(), on, drawn);
                if response.on_hover_text(tr(hint)).clicked() {
                    click = Some(asks);
                }
            }
        }
        let choose = card(
            ui,
            tr("Choose…"),
            tr(CHOOSE_STENCIL).to_string(),
            false,
            |p, r| {
                p.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    "+",
                    egui::FontId::proportional(24.0),
                    theme::TEXT_WEAK,
                );
            },
        );
        if choose
            .on_hover_text(tr("Choose a picture file to paint onto the model"))
            .clicked()
        {
            click = Some(StencilClick::Choose);
        }
    });
    click
}

/// The accessible name of the Stencils tab's choose card.
pub(crate) const CHOOSE_STENCIL: &str = crate::text!("Choose a stencil picture");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_and_smart_mask_has_a_name_and_a_hint() {
        for kind in MaterialKind::ALL {
            assert!(!material_kind_name(kind).is_empty());
        }
        for kind in SmartKind::ALL {
            assert!(!smart_kind_name(kind).is_empty());
            assert!(!smart_kind_hint(kind).is_empty());
        }
    }
}
