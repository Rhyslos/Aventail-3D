//! The brush bar ([decision 0185](../../../docs/decisions/0185-brush-bar-and-tips.md)):
//! along the bottom of the Paint layout, in Coordinates' place (mockup A),
//! a row of brush cards (each with its sample stroke and name), filters,
//! a search box, and + to keep the brush as it is set now.
//!
//! A brush is a preset: a tip and the settings that make it (hardness,
//! spacing, flow and, in a brush of one's own, how the pen's pressure
//! changes it). The size and colour are left as they are, so changing
//! brushes doesn't lose them, and so is the pen by the brushes that come
//! with the app (decision 0337).

use crate::attributes::BrushSettings;
use crate::brush_pictures::{BrushPictures, CARD_PICTURE};
use crate::icons::Icon;
use crate::pen::Curve;
use crate::text::tr;
use crate::theme;
use egui::{Rect, Ui};
use fileio::preset::{BrushForm, TipRef};
use paint::tip::Tip;
use paint::{BrushKind, Form, Grain, Grow, Turns, Vary};
use sculpt::Alpha;
use sculpt::alpha::Made;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Accessible name of the bar's row of brushes, and the label tests look
/// for.
pub(crate) const BRUSH_ROW_LABEL: &str = crate::text!("Brush cards");

/// The + button's accessible name.
pub(crate) const KEEP_LABEL: &str = crate::text!("Keep this brush");

/// The most brushes a person may keep.
pub(crate) const MAX_SAVED: usize = 200;

/// A brush: a tip and the settings that make it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrushPreset {
    /// Its name.
    pub name: String,
    /// Its tip, by number (`paint::tip::Tip::index`).
    pub tip: u8,
    /// Hardness, 0 to 1.
    pub hardness: f32,
    /// Spacing, as a share of its width.
    pub spacing: f32,
    /// Flow, 0 to 1.
    pub flow: f32,
    /// Whether pressure changes the size, and its least share.
    pub size_pressure: Option<f32>,
    /// Whether pressure changes the flow, and its least share.
    pub flow_pressure: Option<f32>,
    /// What it does, by number (`paint::BrushKind::index`): paint, or an
    /// effect brush (decision 0186). Brushes kept before effects paint.
    #[serde(default)]
    pub kind: u8,
    /// How its dabs are laid on the surface, by number
    /// (`paint::Alignment::index`, decision 0217); none keeps the way in
    /// use (the built-in brushes, and brushes kept before alignments).
    #[serde(default)]
    pub alignment: Option<u8>,
    /// How size and flow grow with the pressure, by number
    /// (`pen::Curve::index`, decision 0337); none keeps the way in use
    /// (brushes kept before it was remembered).
    #[serde(default)]
    pub size_curve: Option<u8>,
    /// The same for the flow.
    #[serde(default)]
    pub flow_curve: Option<u8>,
    /// How flat it is, which way it lies and how its dabs vary (decision
    /// 0349); none for a plain one, as every brush kept before is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<BrushForm>,
    /// The picture its tip is, if it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<TipRef>,
    /// Whether it leaves how the pen's pressure works as it is: the
    /// brushes that come with the app do.
    #[serde(skip)]
    pub leaves_pressure: bool,
}

impl BrushPreset {
    fn new(name: &str, tip: Tip, hardness: f32, spacing: f32, flow: f32) -> Self {
        Self {
            name: name.to_string(),
            tip: tip.index(),
            hardness,
            spacing,
            flow,
            size_pressure: Some(0.1),
            flow_pressure: None,
            kind: 0,
            alignment: None,
            size_curve: None,
            flow_curve: None,
            form: None,
            picture: None,
            leaves_pressure: true,
        }
    }

    /// The same with `form`.
    fn formed(self, form: Form) -> Self {
        Self {
            form: Some(BrushForm::of(&form)),
            ..self
        }
    }

    /// A brush that stamps `picture`, its dabs `spacing` apart and laid as
    /// `form` says.
    fn stamping(name: &str, picture: Made, spacing: f32, form: Form) -> Self {
        Self {
            picture: Some(TipRef::Made(picture.index())),
            ..Self::new(name, Tip::Picture, 1.0, spacing, 1.0).formed(form)
        }
    }

    /// A brush that changes what is painted. The pen's pressure works as it
    /// did: choosing a brush mustn't quietly turn it off or on (reviews
    /// found both).
    fn effect(name: &str, kind: BrushKind, hardness: f32, flow: f32) -> Self {
        Self {
            kind: kind.index(),
            ..Self::new(name, Tip::Round, hardness, 0.08, flow)
        }
    }

    /// The brush the settings make now, called `name`.
    pub(crate) fn of(name: &str, settings: &BrushSettings) -> Self {
        Self {
            name: name.chars().take(80).collect(),
            tip: settings.brush.tip.index(),
            hardness: settings.brush.hardness,
            spacing: settings.brush.spacing,
            flow: settings.brush.flow,
            size_pressure: settings
                .size_pressure
                .on
                .then_some(settings.size_pressure.least),
            flow_pressure: settings
                .flow_pressure
                .on
                .then_some(settings.flow_pressure.least),
            kind: match settings.brush.kind {
                // The eraser keeps a brush as a paint brush.
                BrushKind::Erase => 0,
                kind => kind.index(),
            },
            alignment: Some(settings.brush.alignment.index()),
            size_curve: Some(settings.size_pressure.curve.index()),
            flow_curve: Some(settings.flow_pressure.curve.index()),
            form: (settings.brush.form != Form::default())
                .then(|| BrushForm::of(&settings.brush.form)),
            picture: (settings.picture).filter(|_| settings.brush.tip == Tip::Picture),
            leaves_pressure: false,
        }
    }

    /// What it does.
    pub(crate) fn kind(&self) -> BrushKind {
        BrushKind::from_index(self.kind).unwrap_or_default()
    }

    /// Its tip.
    pub(crate) fn tip(&self) -> Tip {
        Tip::from_index(self.tip).unwrap_or_default()
    }

    /// Its form: a plain one when it has none of its own.
    pub(crate) fn form(&self) -> Form {
        self.form.and_then(|f| f.form()).unwrap_or_default()
    }

    /// It as a brush, but for its size and colour.
    pub(crate) fn brush(&self) -> paint::Brush {
        paint::Brush {
            tip: self.tip(),
            hardness: self.hardness,
            spacing: self.spacing,
            flow: self.flow,
            form: self.form(),
            ..paint::Brush::default()
        }
    }

    /// Takes it up in `settings`, keeping their size and colour.
    pub(crate) fn apply(&self, settings: &mut BrushSettings) {
        settings.brush.tip = self.tip();
        settings.brush.hardness = self.hardness;
        settings.brush.spacing = self.spacing;
        settings.brush.flow = self.flow;
        settings.brush.form = self.form();
        settings.picture = self.picture.or(settings.picture);
        if !self.leaves_pressure {
            for (now, least, curve) in [
                (
                    &mut settings.size_pressure,
                    self.size_pressure,
                    self.size_curve,
                ),
                (
                    &mut settings.flow_pressure,
                    self.flow_pressure,
                    self.flow_curve,
                ),
            ] {
                now.on = least.is_some();
                now.least = least.unwrap_or(now.least);
                now.curve = curve.and_then(Curve::from_index).unwrap_or(now.curve);
            }
        }
        let kind = self.kind();
        if kind != BrushKind::Paint || settings.brush.kind != BrushKind::Erase {
            settings.brush.kind = kind;
        }
        if let Some(alignment) = self.alignment.and_then(paint::Alignment::from_index) {
            settings.brush.alignment = alignment;
        }
        // (Taken up while shapes are outlined, it draws their outline.)
        let outlines = settings.tool == crate::attributes::PaintTool::Shapes
            && settings.shape.lays.outlines()
            && matches!(settings.brush.kind, BrushKind::Paint | BrushKind::Erase);
        if !outlines {
            settings.tool = crate::attributes::PaintTool::Brush;
        }
        settings.brush = settings.brush.clamped();
    }

    /// Whether it is what the settings are now.
    pub(crate) fn matches(&self, settings: &BrushSettings) -> bool {
        let now = Self::of(&self.name, settings);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let kind = |k: BrushKind| if k == BrushKind::Erase { 0 } else { k.index() };
        kind(settings.brush.kind) == self.kind
            && now.tip == self.tip
            && close(now.hardness, self.hardness)
            && close(now.spacing, self.spacing)
            && close(now.flow, self.flow)
            && self.form() == settings.brush.form
            && (self.tip() != Tip::Picture || self.picture == settings.picture)
            && self.alignment.is_none_or(|a| now.alignment == Some(a))
            && (self.leaves_pressure || self.presses_as(&now))
    }

    /// Whether the pen's pressure works in it as in `other`.
    fn presses_as(&self, other: &Self) -> bool {
        let same = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-3,
            (None, None) => true,
            _ => false,
        };
        // How it grows only counts while it does, and once it was kept.
        let curve = |on: Option<f32>, a: Option<u8>, b: Option<u8>| {
            on.is_none() || a.is_none() || b.is_none() || a == b
        };
        same(self.size_pressure, other.size_pressure)
            && same(self.flow_pressure, other.flow_pressure)
            && curve(self.size_pressure, self.size_curve, other.size_curve)
            && curve(self.flow_pressure, self.flow_curve, other.flow_curve)
    }

    /// Whether its numbers are in range.
    pub(crate) fn is_valid(&self) -> bool {
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        self.name.chars().count() <= 80
            && Tip::from_index(self.tip).is_some()
            && unit(self.hardness)
            && unit(self.flow)
            && self.spacing.is_finite()
            && (0.01..=4.0).contains(&self.spacing)
            && self.size_pressure.is_none_or(unit)
            && self.flow_pressure.is_none_or(unit)
            && BrushKind::from_index(self.kind).is_some()
            && self.form.is_none_or(|f| f.form().is_some())
            && self.picture.is_none_or(|p| match p {
                TipRef::Made(made) => Made::from_index(made).is_some(),
                TipRef::Own(_) => true,
            })
            && (self.picture.is_some() || self.tip() != Tip::Picture)
            && self
                .alignment
                .is_none_or(|a| paint::Alignment::from_index(a).is_some())
            && [self.size_curve, self.flow_curve]
                .into_iter()
                .flatten()
                .all(|c| Curve::from_index(c).is_some())
    }
}

/// The brushes that come with the app: those that lay paint in the order a
/// hand-painted texture is made, from broad to fine to the details stamped
/// on (decision 0349), then those that change it.
pub(crate) fn built_in() -> Vec<BrushPreset> {
    let flat = |roundness: f32| Form {
        roundness,
        ..Form::default()
    };
    let varied = |vary: Vary| Form {
        vary,
        ..Form::default()
    };
    vec![
        BrushPreset::new(tr("Soft round"), Tip::Round, 0.0, 0.08, 0.6),
        BrushPreset::new(tr("Hard round"), Tip::Round, 0.95, 0.08, 1.0),
        BrushPreset::new(tr("Block-in"), Tip::Square, 0.9, 0.03, 1.0).formed(flat(0.55)),
        // Broad one way and thin the other, and turned by hand.
        BrushPreset::new(tr("Flat"), Tip::Square, 0.85, 0.02, 1.0).formed(Form {
            angle: 45.0,
            turns: Turns::Fixed,
            ..flat(0.2)
        }),
        BrushPreset::new(tr("Soft shading"), Tip::Round, 0.0, 0.06, 0.15),
        BrushPreset::new(tr("Edges"), Tip::Chalk, 0.95, 0.05, 1.0).formed(Form {
            grain: Grain {
                coarse: 0.5,
                much: 0.5,
            },
            ..Form::default()
        }),
        BrushPreset::new(tr("Chalk"), Tip::Chalk, 0.6, 0.1, 0.9),
        BrushPreset::new(tr("Bristle"), Tip::Bristle, 0.7, 0.05, 0.8),
        BrushPreset::new(tr("Dry brush"), Tip::DryBrush, 0.8, 0.05, 0.9),
        BrushPreset::stamping(
            tr("Splatter"),
            Made::Splatter,
            0.45,
            varied(Vary {
                size: 0.65,
                angle: 1.0,
                place: 0.35,
                ..Vary::default()
            }),
        ),
        BrushPreset::stamping(
            tr("Chips"),
            Made::Chip,
            0.4,
            varied(Vary {
                size: 0.75,
                angle: 1.0,
                place: 0.5,
                ..Vary::default()
            }),
        ),
        BrushPreset::stamping(
            tr("Leaves"),
            Made::Leaf,
            0.3,
            // From both sides of a branch, some over it. With that off they
            // lie scattered, as on a forest floor.
            Form {
                grow: Some(Grow::default()),
                ..varied(Vary {
                    size: 0.4,
                    angle: 0.4,
                    place: 0.45,
                    hue: 0.04,
                    saturation: 0.12,
                    lightness: 0.14,
                    ..Vary::default()
                })
            },
        ),
        // The glint on each stays up, however the row of them goes.
        BrushPreset::stamping(
            tr("Rivets"),
            Made::Rivet,
            1.8,
            Form {
                turns: Turns::Fixed,
                ..Form::default()
            },
        ),
        // A strip of cloth: each dab is a band of it a quarter as deep as
        // wide, laid right after the last.
        BrushPreset::stamping(tr("Fabric"), Made::Weave, 0.25, Form::default()),
        BrushPreset::effect(tr("Smudge"), BrushKind::Smudge, 0.4, 0.8),
        BrushPreset::effect(tr("Blend"), BrushKind::Blend, 0.2, 0.5),
        BrushPreset::effect(tr("Blur"), BrushKind::Blur, 0.3, 0.6),
        BrushPreset::effect(tr("Hue shift"), BrushKind::HueShift, 0.5, 0.4),
        BrushPreset::effect(tr("Projection"), BrushKind::Projection, 0.6, 1.0),
        BrushPreset::effect(tr("Clone"), BrushKind::Clone, 0.6, 1.0),
        BrushPreset::effect(tr("Seam blend"), BrushKind::SeamBlend, 0.5, 1.0),
    ]
}

/// The picture of a brush that changes what is painted, for its card and
/// the brush list, the same as its tool's where it has one; `None` for one that lays paint.
pub(crate) fn effect_icon(kind: BrushKind) -> Option<Icon> {
    Some(match kind {
        BrushKind::Paint | BrushKind::Erase => return None,
        BrushKind::Smudge => Icon::PaintSmudge,
        BrushKind::Blend => Icon::PaintBlend,
        BrushKind::Blur => Icon::PaintBlur,
        BrushKind::HueShift => Icon::PaintHueShift,
        BrushKind::Projection => Icon::PaintProjection,
        BrushKind::Clone => Icon::PaintClone,
        BrushKind::SeamBlend => Icon::PaintSeams,
    })
}

/// Which brushes the bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Filter {
    #[default]
    All,
    /// The brushes that come with the app.
    BuiltIn,
    /// The brushes that change what is painted: smudge, blend, blur, hue
    /// shift, projection, clone and seam blend.
    Effects,
    /// The person's own.
    Saved,
}

/// The brush bar's state.
#[derive(Default)]
pub(crate) struct BrushBar {
    filter: Filter,
    search: String,
    /// The name typed for a brush being kept, while + is open.
    naming: Option<String>,
}

impl std::fmt::Debug for BrushBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrushBar")
            .field("filter", &self.filter)
            .field("search", &self.search)
            .finish()
    }
}

/// What the bar changed in the person's own brushes.
pub(crate) enum SavedChange {
    Add(BrushPreset),
    Remove(usize),
    /// Save your own brushes in a preset file (decision 0206).
    SaveFile,
    /// Load brushes from a preset file.
    LoadFile,
}

/// The least gap kept between the filters and the buttons on their
/// right.
const GAP: f32 = 8.0;

/// The search field's width when there is room, and the least it narrows
/// to before the buttons and it move onto a line of their own.
const SEARCH_MOST: f32 = 160.0;
const SEARCH_LEAST: f32 = 60.0;

impl BrushBar {
    /// Draws the bar; choosing a brush changes `settings`. `pictures` are
    /// the brushes' and the person's `own` tips'. Changes to the
    /// person's own brushes are returned.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        settings: &mut BrushSettings,
        saved: &[BrushPreset],
        (pictures, own): (&mut BrushPictures, &[Arc<Alpha>]),
        lead: impl FnOnce(&mut Ui),
    ) -> Option<SavedChange> {
        let mut change = None;
        // The shelf's tabs first (decision 0213), then the filters; the
        // search and the keep, save and load buttons on the right, as in
        // the mockup (decision 0229). When they don't all fit on one line
        // (a review found the buttons drawn over the filters), the buttons
        // and search go on a line of their own, still on the right.
        // The buttons' width (without the search field) as last drawn.
        let buttons_id = ui.id().with("brush_bar_buttons_width");
        let buttons: f32 = ui.data(|d| d.get_temp(buttons_id)).unwrap_or(f32::INFINITY);
        let spacing = ui.spacing().item_spacing.x;
        let mut beside = false;
        ui.horizontal_wrapped(|ui| {
            lead(ui);
            ui.selectable_value(&mut self.filter, Filter::All, tr("All"));
            ui.selectable_value(&mut self.filter, Filter::BuiltIn, tr("Built in"));
            ui.selectable_value(&mut self.filter, Filter::Effects, tr("Effects"));
            ui.selectable_value(&mut self.filter, Filter::Saved, tr("Saved"));
            // The search narrows (down to SEARCH_LEAST) before the
            // buttons move down.
            let left = ui.available_size_before_wrap().x - GAP - buttons - spacing;
            beside = left >= SEARCH_LEAST;
            if beside {
                let search = left.min(SEARCH_MOST);
                self.tools_right(ui, settings, saved, &mut change, (search, buttons_id));
            }
        });
        if !beside {
            ui.horizontal(|ui| {
                let left = ui.available_width() - buttons - spacing;
                let search = left.clamp(SEARCH_LEAST, SEARCH_MOST);
                self.tools_right(ui, settings, saved, &mut change, (search, buttons_id));
            });
        }
        let search = self.search.trim().to_lowercase();
        let shown = |p: &BrushPreset| search.is_empty() || p.name.to_lowercase().contains(&search);
        let built = built_in();
        let mut cards: Vec<(Option<usize>, &BrushPreset)> = Vec::new();
        let effect = |p: &BrushPreset| p.kind() != BrushKind::Paint;
        if self.filter != Filter::Saved {
            cards.extend(
                built
                    .iter()
                    .filter(|p| shown(p) && (self.filter != Filter::Effects || effect(p)))
                    .map(|p| (None, p)),
            );
        }
        if matches!(self.filter, Filter::All | Filter::Saved | Filter::Effects) {
            cards.extend(
                saved
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| shown(p) && (self.filter != Filter::Effects || effect(p)))
                    .map(|(i, p)| (Some(i), p)),
            );
        }
        let response = egui::ScrollArea::horizontal()
            .id_salt("brush_bar_cards")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if cards.is_empty() {
                        ui.label(
                            egui::RichText::new(tr("No brushes match.")).color(theme::TEXT_WEAK),
                        );
                    }
                    for (saved_at, preset) in &cards {
                        let chosen = preset.matches(settings);
                        let card = card(ui, preset, chosen, (&mut *pictures, own));
                        if card.clicked() {
                            preset.apply(settings);
                        }
                        if let Some(i) = saved_at {
                            card.context_menu(|ui| {
                                if ui.button(tr("Delete this brush")).clicked() {
                                    change = Some(SavedChange::Remove(*i));
                                    ui.close();
                                }
                            });
                        }
                    }
                })
                .response
            })
            .inner;
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, tr(BRUSH_ROW_LABEL))
        });
        change
    }

    /// The search field (`search_width` wide) and the keep, save and load
    /// buttons, from the right edge leftwards; how wide the buttons came
    /// out is kept under `buttons_id`.
    fn tools_right(
        &mut self,
        ui: &mut Ui,
        settings: &BrushSettings,
        saved: &[BrushPreset],
        change: &mut Option<SavedChange>,
        (search_width, buttons_id): (f32, egui::Id),
    ) {
        let (used, search_used) = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let search = ui.add(
                    // Steady ids: the search and the name field move between
                    // the filters' line and a line of their own, and must keep
                    // the keyboard when they do.
                    egui::TextEdit::singleline(&mut self.search)
                        .id(egui::Id::new("brush_bar_search"))
                        .hint_text(tr("Search"))
                        .desired_width(search_width),
                );
                let search_used = search.rect.width();
                search.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::TextEdit,
                        true,
                        tr("Search brushes"),
                    )
                });
                // (Short on screen, where the tab says of what; whole to
                // whoever has them read out.)
                let load = ui.button(tr("Load…"));
                load.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Load brushes…"))
                });
                if load
                    .on_hover_text(tr("Add the brushes in a preset file to your own"))
                    .clicked()
                {
                    *change = Some(SavedChange::LoadFile);
                }
                let any = !saved.is_empty();
                let save = ui.add_enabled(any, egui::Button::new(tr("Save…")));
                save.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, any, tr("Save brushes…"))
                });
                if save
                    .on_disabled_hover_text(tr(
                        "You have no brushes of your own yet: + keeps the brush as it is set now",
                    ))
                    .on_hover_text(tr(
                        "Keep your own brushes in a preset file, to use in another project or on \
                         another computer, or to share",
                    ))
                    .clicked()
                {
                    *change = Some(SavedChange::SaveFile);
                }
                match &mut self.naming {
                    None => {
                        let keep = ui.button("+");
                        keep.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                tr(KEEP_LABEL),
                            )
                        });
                        if keep
                            .on_hover_text(tr("Keep the brush as it is set now, under a name"))
                            .clicked()
                        {
                            self.naming = Some(tr("My brush").to_string());
                        }
                    }
                    Some(name) => {
                        // Right to left: Cancel, Keep, then the name.
                        if ui.button(tr("Cancel")).clicked() {
                            self.naming = None;
                        } else {
                            let keep = ui.button(tr("Keep")).clicked();
                            let field = ui.add(
                                egui::TextEdit::singleline(name)
                                    .id(egui::Id::new("brush_bar_keep_name"))
                                    .desired_width(110.0),
                            );
                            field.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::TextEdit,
                                    true,
                                    tr("Name of the brush to keep"),
                                )
                            });
                            let enter =
                                field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (keep || enter) && !name.trim().is_empty() {
                                if saved.len() < MAX_SAVED {
                                    *change = Some(SavedChange::Add(BrushPreset::of(
                                        name.trim(),
                                        settings,
                                    )));
                                }
                                self.naming = None;
                            }
                        }
                    }
                }
                (ui.min_rect().width(), search_used)
            })
            .inner;
        let buttons = used - search_used - ui.spacing().item_spacing.x;
        let before: Option<f32> = ui.data(|d| d.get_temp(buttons_id));
        if before.is_none_or(|b| (b - buttons).abs() > 0.5) {
            ui.data_mut(|d| d.insert_temp(buttons_id, buttons));
            ui.ctx().request_repaint();
        }
    }
}

/// One brush's card (decision 0229): a stroke painted with it, with its name
/// under it.
fn card(
    ui: &mut Ui,
    preset: &BrushPreset,
    chosen: bool,
    (pictures, own): (&mut BrushPictures, &[Arc<Alpha>]),
) -> egui::Response {
    let effect = effect_icon(preset.kind());
    let stroke = effect
        .is_none()
        .then(|| pictures.stroke(ui.ctx(), &preset.brush(), (preset.picture, own)));
    crate::shelf_cards::card_with(
        ui,
        (&preset.name, crate::trf!("{} {}", tr("Brush"), preset.name)),
        chosen,
        CARD_PICTURE,
        |painter, rect| {
            if let Some(stroke) = stroke {
                crate::brush_pictures::draw(painter, stroke, rect);
            }
            // A brush that changes what is painted: what it does tells more
            // than its tip, which is round for nearly all.
            if let Some(icon) = effect {
                let side = rect.height() * 0.62;
                let at = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
                crate::icons::paint(painter, at, icon, theme::TEXT_STRONG);
            }
        },
    )
}
